//! The fact collector of a check. The stock `rustc` or `clippy-driver` loads it with `-Zcodegen-backend`, so one
//! compile gives the diagnostics, the Clippy lints and the facts. It gives each method of the backend to the LLVM
//! backend, so the outputs of the compile stay those of the driver.
//!
//! After the analysis of a crate, it writes `<out-dir>/<crate><extra>.facts` in the state encoding of Subrosa
//! (`format::state`): each integer and length is an unsigned LEB128 varint. A crate with an error gets the facts that
//! type checking gives: a name that it could not resolve or type has no reference.
//!
//! | Field | Encoding |
//! | --- | --- |
//! | magic, `sr-facts` | 8 bytes |
//! | version | varint |
//! | source files | count, then each file |
//! | definitions | count, then each definition |
//! | references | count, then each reference |
//! | bindings | count, then each binding |
//! | exports | count, then each export |
//!
//! A file has the name that the JSON diagnostics give, then its lines and its characters of more than one byte. Its lines
//! are a count, then the start of each line minus the start of the line before it. Its characters are a count, then the
//! start of each character minus the start of the character before it, and the bytes of the character. A start counts
//! the bytes of the file on disk. A line ends at `\n`, and the first line starts after a byte order mark.
//!
//! A definition has its `DefPathHash` (16 bytes, little-endian), whether the crate defines it, its kind, name and path,
//! then the place of its name and the place of its head. The head of a module of the crate is its body, which for a
//! module file is that whole file. A place is `0`, or `1` and a file, a start and a length. The start and length count
//! the bytes of the file on disk. A reference has the place of its name, its target, its owner
//! and whether it calls the target. A target below the count of definitions names a definition. Another target names
//! the binding at the target minus that count. A binding has the place of its name and its type, which is empty when
//! the type holds an error. The references and the bindings come in the order of their places. An export is a name that
//! a module, an enum, a trait or a type holds: the definition that holds it, its name and the definition that it names.
//! A module of the crate gives each name that it binds, also a private item or import. Another holder gives each public
//! name that another crate can use.
//!
//! With the variable [`API`], which names crates separated by `,`, the collector writes only the public names of each
//! of them that an `extern crate` item of the compile names, from their metadata, with no references and no bindings.
//! Their paths are canonical, not the paths through the `extern crate` item. Subrosa sets it on the compile of an empty
//! crate (`ops::editor::api`), so the public names of a dependency or of the sysroot need no second check of their
//! source.
//!
//! Subrosa builds this file with `rustc --crate-type dylib -L <sysroot>/lib` once for each toolchain. It compiles
//! against the compiler API of 1.100 and later: `cfg(version("1.102"))` selects each form that changed in 1.102.
#![feature(rustc_private, cfg_version)]
extern crate rustc_codegen_llvm;
extern crate rustc_codegen_ssa;
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_metadata;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_structures;

use std::{
    any::Any,
    collections::{HashMap, HashSet},
    sync::{Arc, OnceLock},
};

use rustc_codegen_ssa::{CompiledModules, CrateInfo, TargetConfig, traits::CodegenBackend};
use rustc_hir::{
    self as hir, HirId,
    def::{DefKind, MacroKinds, Res},
    def_id::{DefId, LOCAL_CRATE},
    intravisit::{self, Visitor},
};
use rustc_metadata::{EncodedMetadata, creader::MetadataLoaderDyn};
#[cfg(version("1.102"))]
use rustc_middle::dep_graph::IncrCompSession;
#[cfg(not(version("1.102")))]
use rustc_middle::dep_graph::WorkProductMap;
use rustc_middle::{
    hir::nested_filter,
    ty::{
        self, TyCtxt, TypeVisitableExt, TypeckResults,
        print::{with_forced_trimmed_paths, with_no_trimmed_paths, with_no_visible_paths, with_resolve_crate_name},
    },
    util::Providers,
};
#[cfg(not(version("1.102")))]
use rustc_session::IncrCompSession;
use rustc_session::{
    CodegenBackendInit, EarlySession, Session,
    config::{OutputFilenames, PrintRequest},
};
use rustc_span::{Ident, RelativeBytePos, SourceFile, Span, fatal_error::catch_fatal_errors};
use rustc_structures::CrateType;

/// The most definitions, references, bindings and exports of one crate. A larger crate writes no facts.
const LIMIT: usize = 1 << 22;

/// The variable that selects the public names of the crates that the compile names (`exec::api`).
const API: &str = "SR_FACTS_API";

/// The required analysis of the compiler, which the collector runs first.
static ANALYSIS: OnceLock<for<'tcx> fn(TyCtxt<'tcx>, ())> = OnceLock::new();

/// Runs the required analysis. Then writes the facts of the crate, also when it has an error: the compiler stops after
/// this query. Before 1.102 the query stops the compiler itself with a fatal error, which waits for the facts. A panic of
/// rustc goes on at once. The query runs in each compile, also an incremental one. Each query of the visitor gives no
/// answer, and does not stop the compiler, for a node that type checking did not type.
fn analysis(tcx: TyCtxt<'_>, (): ()) {
    let stop = ANALYSIS.get().and_then(|original| catch_fatal_errors(|| original(tcx, ())).err());
    facts(tcx);
    if let Some(stop) = stop {
        stop.raise();
    }
}

/// Writes the facts of the crate of `tcx`, after its analysis.
fn facts(tcx: TyCtxt<'_>) {
    let api = std::env::var(API).ok();
    let mut facts = Facts {
        tcx,
        typeck: None,
        files: Vec::new(),
        file: HashMap::new(),
        defs: Vec::new(),
        def: HashMap::new(),
        refs: Vec::new(),
        seen: HashSet::new(),
        calls: HashSet::new(),
        bindings: Vec::new(),
        binding: HashMap::new(),
        placed: HashMap::new(),
        exports: Vec::new(),
        exported: HashSet::new(),
        walked: HashSet::new(),
        canonical: api.is_some(),
        full: false,
    };
    let items = tcx.hir_crate_items(()).definitions();
    if let Some(api) = &api {
        // Each crate also names the `std` that rustc injects, which only the compile of the sysroot asks for.
        let named = items.filter(|&id| tcx.def_kind(id) == DefKind::ExternCrate);
        for krate in named.filter_map(|id| tcx.extern_mod_stmt_cnum(id)) {
            if api.split(',').any(|name| tcx.crate_name(krate).as_str() == name) {
                facts.walk(krate.as_def_id(), true);
            }
        }
    } else {
        for id in items {
            if named(tcx.def_kind(id)).is_some() {
                facts.def(id.to_def_id());
            }
        }
        tcx.hir_visit_all_item_likes_in_crate(&mut facts);
        facts.walk(LOCAL_CRATE.as_def_id(), false);
    }
    if facts.full {
        return;
    }
    // A failed write leaves no file. Subrosa then reports the facts of the unit as missing.
    drop(std::fs::write(
        tcx.output_filenames(()).with_extension("facts"),
        facts.encode(),
    ));
}

/// The facts of one crate while the collector visits it.
struct Facts<'tcx> {
    tcx: TyCtxt<'tcx>,
    typeck: Option<&'tcx TypeckResults<'tcx>>,
    files: Vec<Arc<SourceFile>>,
    /// The index of each file, by its start in the source map.
    file: HashMap<u32, u32>,
    defs: Vec<DefId>,
    def: HashMap<DefId, u32>,
    refs: Vec<Ref>,
    /// Each reference by its place and target. Expansions of one macro give one reference.
    seen: HashSet<(Place, Target)>,
    /// The place of the name of each callee.
    calls: HashSet<Place>,
    /// Each export: the definition that holds the name, the name, and the definition that it names.
    exports: Vec<(u32, String, u32)>,
    exported: HashSet<(u32, rustc_span::Symbol, u32)>,
    /// Each module, enum, trait and type whose public names the collector wrote.
    walked: HashSet<DefId>,
    /// The paths are canonical, for the public names of other crates.
    canonical: bool,
    bindings: Vec<(Place, String)>,
    binding: HashMap<HirId, u32>,
    /// The binding at each place. An `async fn` binds each parameter again in its body, at the place of the
    /// parameter, and the uses name that second binding. Both are one binding of the facts.
    placed: HashMap<Place, u32>,
    /// The crate has more facts than [`LIMIT`].
    full: bool,
}

/// A file, the start of a name in it and its length, in bytes of the file on disk.
type Place = (u32, u32, u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Def(u32),
    Local(HirId),
}

struct Ref {
    place: Place,
    target: Target,
    owner: u32,
}

/// The kind name of a definition that a reader can list or show. Other kinds are only targets.
fn named(kind: DefKind) -> Option<&'static str> {
    Some(match kind {
        DefKind::Mod => "module",
        DefKind::Struct => "struct",
        DefKind::Union => "union",
        DefKind::Enum => "enum",
        DefKind::Variant => "variant",
        DefKind::Trait | DefKind::TraitAlias => "trait",
        DefKind::TyAlias | DefKind::ForeignTy | DefKind::AssocTy => "type",
        DefKind::TyParam => "type-parameter",
        DefKind::ConstParam => "const-parameter",
        DefKind::Fn => "function",
        DefKind::AssocFn => "method",
        DefKind::Const { .. } | DefKind::AssocConst { .. } => "constant",
        DefKind::Static { .. } => "static",
        DefKind::Macro(kinds) if kinds.contains(MacroKinds::BANG) => "macro",
        // A macro that only an attribute or a derive can call.
        DefKind::Macro(_) => "attribute",
        DefKind::ExternCrate => "crate",
        DefKind::Field => "field",
        _ => return None,
    })
}

impl<'tcx> Facts<'tcx> {
    /// The place of `ident` when its span holds its name in a source file. A `local` place is in a file of this crate,
    /// so the expansion of a macro of another crate gives no reference in the files of that crate.
    ///
    /// Only the text of this crate proves a name. A read of a file of another crate is an input of the compile that
    /// its key does not hold, so the place of such a name comes from the metadata alone.
    fn place(&mut self, ident: Ident, local: bool) -> Option<Place> {
        let span = ident.span;
        let map = self.tcx.sess.source_map();
        if map.lookup_source_file(span.lo()).cnum != LOCAL_CRATE {
            return (!local).then(|| self.span(span)).flatten();
        }
        let text = map.span_to_snippet(span).ok()?;
        if text.strip_prefix("r#").unwrap_or(&text) != ident.name.as_str() {
            return None;
        }
        self.span(span)
    }

    /// The place of `span`, which starts and ends in one source file.
    fn span(&mut self, span: Span) -> Option<Place> {
        let map = self.tcx.sess.source_map();
        let file = map.lookup_source_file(span.lo());
        if span.is_dummy() || span.hi() < span.lo() || span.hi() > file.end_position() {
            return None;
        }
        let start = file.original_relative_byte_pos(span.lo()).0;
        let end = file.original_relative_byte_pos(span.hi()).0;
        let next = self.files.len() as u32;
        let index = *self.file.entry(file.start_pos.0).or_insert_with(|| {
            self.files.push(file.clone());
            next
        });
        Some((index, start, end - start))
    }

    fn def(&mut self, id: DefId) -> u32 {
        // A constructor stands for its struct or variant.
        let id = match self.tcx.def_kind(id) {
            DefKind::Ctor(..) => self.tcx.parent(id),
            _ => id,
        };
        let next = self.defs.len() as u32;
        *self.def.entry(id).or_insert_with(|| {
            self.defs.push(id);
            next
        })
    }

    fn reference(&mut self, ident: Ident, target: Target, owner: hir::OwnerId) {
        if self.refs.len() + self.defs.len() + self.bindings.len() >= LIMIT {
            self.full = true;
            return;
        }
        let Some(place) = self.place(ident, true) else { return };
        if self.seen.insert((place, target)) {
            let owner = self.def(owner.to_def_id());
            self.refs.push(Ref { place, target, owner });
        }
    }

    fn resolved(&mut self, ident: Ident, res: Res, owner: hir::OwnerId) {
        match res {
            Res::Def(kind, id) if !matches!(kind, DefKind::Use | DefKind::Impl { .. }) => {
                let target = Target::Def(self.def(id));
                self.reference(ident, target, owner);
            }
            Res::Local(binding) => self.reference(ident, Target::Local(binding), owner),
            // `Self` names the type of its impl, or the type that holds it.
            Res::SelfTyAlias { alias_to: id, .. } | Res::SelfCtor(id) => {
                if let Some(adt) = self.tcx.type_of(id).skip_binder().ty_adt_def() {
                    let target = Target::Def(self.def(adt.did()));
                    self.reference(ident, target, owner);
                }
            }
            _ => {}
        }
    }

    /// Records each name below `root`: the children of each module, the variants of each enum, the items of each trait
    /// and the public items of the inherent impls of each type, with no `#[doc(hidden)]` or unstable name. A module of
    /// this crate gives each name that it binds, so completion in it lists its private items and imports. Another module
    /// gives its public names. Each holder comes once. A module of another crate comes only when `other`, because the
    /// facts of that crate hold it.
    fn walk(&mut self, root: DefId, other: bool) {
        let tcx = self.tcx;
        if !self.walked.insert(root) {
            return;
        }
        let mut holders = vec![root];
        while let Some(holder) = holders.pop() {
            let kind = tcx.def_kind(holder);
            let mut names: Vec<(rustc_span::Symbol, DefId)> = match kind {
                // `module_children` has no local provider, so a module of this crate takes the local query.
                DefKind::Mod => (holder.as_local())
                    .map_or_else(|| tcx.module_children(holder), |local| tcx.module_children_local(local))
                    .iter()
                    // A private `extern crate` item or `use` of a crate adds no name: the extern prelude holds each crate.
                    .filter(|child| {
                        child.vis.is_public()
                            || (holder.is_local()
                                && !matches!(child.res, Res::Def(DefKind::Mod, id) if id.is_crate_root()))
                    })
                    .filter_map(|child| match child.res {
                        Res::Def(kind, id) if named(kind).is_some() => Some((child.ident.name, id)),
                        _ => None,
                    })
                    .collect(),
                DefKind::Enum => (tcx.adt_def(holder).variants().iter())
                    .map(|variant| (variant.name, variant.def_id))
                    .collect(),
                DefKind::Trait => (tcx.associated_item_def_ids(holder).iter())
                    .filter_map(|&item| Some((tcx.opt_item_name(item)?, item)))
                    .collect(),
                _ => Vec::new(),
            };
            if matches!(kind, DefKind::Struct | DefKind::Enum | DefKind::Union) {
                for &implementation in tcx.inherent_impls(holder) {
                    let items = tcx.associated_item_def_ids(implementation).iter();
                    let public = items.filter(|&&item| tcx.visibility(item).is_public());
                    names.extend(public.filter_map(|&item| Some((tcx.opt_item_name(item)?, item))));
                }
            }
            let parent = self.def(holder);
            for (name, id) in names {
                if self.exports.len() + self.defs.len() >= LIMIT {
                    self.full = true;
                    return;
                }
                // A crate can name an unstable item only with its feature, which completion does not yet read.
                let unstable = tcx.lookup_stability(id).is_some_and(|stability| stability.is_unstable());
                if named(tcx.def_kind(id)).is_none() || tcx.is_doc_hidden(id) || unstable {
                    continue;
                }
                let target = self.def(id);
                if self.exported.insert((parent, name, target)) {
                    self.exports.push((parent, name.to_string(), target));
                }
                let holds = matches!(
                    tcx.def_kind(id),
                    DefKind::Mod | DefKind::Enum | DefKind::Trait | DefKind::Struct | DefKind::Union
                );
                if holds && (other || id.is_local()) && self.walked.insert(id) {
                    holders.push(id);
                }
            }
        }
    }

    fn encode(&mut self) -> Vec<u8> {
        let tcx = self.tcx;
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(b"sr-facts");
        w.u64(3);
        // The head and name places add files, so encode the definitions first.
        let mut defs = Writer(Vec::new());
        defs.u64(self.defs.len() as u64);
        for index in 0..self.defs.len() {
            let id = self.defs[index];
            defs.0.extend_from_slice(&tcx.def_path_hash(id).0.to_le_bytes());
            defs.0.push(u8::from(id.is_local()));
            defs.str(named(tcx.def_kind(id)).unwrap_or("other"));
            defs.str(tcx.opt_item_name(id).as_ref().map_or("", |name| name.as_str()));
            let path = if self.canonical {
                with_no_visible_paths!(with_no_trimmed_paths!(with_resolve_crate_name!(tcx.def_path_str(id))))
            } else {
                with_no_trimmed_paths!(with_resolve_crate_name!(tcx.def_path_str(id)))
            };
            defs.str(&path);
            let name = (tcx.def_ident_span(id))
                .zip(tcx.opt_item_name(id))
                .and_then(|(span, name)| self.place(Ident::new(name, span), false));
            // Only a module asks for its node: a synthetic definition, such as an `impl Trait` in a trait, has none.
            let local = id.as_local().filter(|_| tcx.def_kind(id) == DefKind::Mod);
            let body = local.and_then(|local| match tcx.hir_node_by_def_id(local) {
                hir::Node::Crate(module) | hir::Node::Item(&hir::Item { kind: hir::ItemKind::Mod(_, module), .. }) => {
                    Some(module.spans.inner_span)
                }
                _ => None,
            });
            let head = match body {
                Some(body) => self.span(body),
                None => (self.span(tcx.def_span(id))).filter(|head| name.is_none_or(|name| name.0 == head.0)),
            };
            for place in [name, head] {
                defs.place(place);
            }
        }
        w.u64(self.files.len() as u64);
        for file in &self.files {
            w.str(&tcx.sess.source_map().filename_for_diagnostics(&file.name).to_string());
            let disk = |at: RelativeBytePos| file.original_relative_byte_pos(file.absolute_position(at)).0;
            let lines = file.lines().iter().map(|&line| (disk(line), None));
            let chars = (file.multibyte_chars.iter()).map(|wide| (disk(wide.pos), Some(wide.bytes)));
            for starts in [lines.collect::<Vec<_>>(), chars.collect()] {
                w.u64(starts.len() as u64);
                let mut last = 0;
                for (start, bytes) in starts {
                    w.u64(u64::from(start.saturating_sub(last)));
                    w.0.extend(bytes);
                    last = start;
                }
            }
        }
        w.0.extend_from_slice(&defs.0);
        // A reader finds the name at a place with a binary search, so the references and bindings go in place order.
        let mut order: Vec<usize> = (0..self.bindings.len()).collect();
        order.sort_by_key(|&binding| self.bindings[binding].0);
        let mut rank = vec![0; order.len()];
        for (at, &binding) in order.iter().enumerate() {
            rank[binding] = at as u64;
        }
        let defs = self.defs.len() as u64;
        let mut refs: Vec<_> = (self.refs.iter())
            .filter_map(|r| {
                let target = match r.target {
                    Target::Def(def) => u64::from(def),
                    Target::Local(binding) => defs + rank[*self.binding.get(&binding)? as usize],
                };
                Some((r.place, target, r.owner))
            })
            .collect();
        refs.sort_unstable();
        w.u64(refs.len() as u64);
        for (place, target, owner) in refs {
            w.place(Some(place));
            w.u64(target);
            w.u64(u64::from(owner));
            w.0.push(u8::from(self.calls.contains(&place)));
        }
        w.u64(self.bindings.len() as u64);
        for (place, ty) in order.into_iter().map(|binding| &self.bindings[binding]) {
            w.place(Some(*place));
            w.str(ty);
        }
        w.u64(self.exports.len() as u64);
        for (parent, name, target) in &self.exports {
            w.u64(u64::from(*parent));
            w.str(name);
            w.u64(u64::from(*target));
        }
        w.0
    }
}

impl<'tcx> Visitor<'tcx> for Facts<'tcx> {
    type NestedFilter = nested_filter::OnlyBodies;

    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> {
        self.tcx
    }

    fn visit_nested_body(&mut self, id: hir::BodyId) {
        let outer = self.typeck.replace(self.tcx.typeck_body(id));
        self.visit_body(self.tcx.hir_body(id));
        self.typeck = outer;
    }

    fn visit_path(&mut self, path: &hir::Path<'tcx>, id: HirId) {
        // The last name of a `use` path has no resolution of its own. Its path has one for each namespace.
        if let Some(last) = path.segments.last()
            && matches!(last.res, Res::Err)
        {
            self.resolved(last.ident, path.res, id.owner);
        }
        intravisit::walk_path(self, path);
    }

    fn visit_path_segment(&mut self, segment: &'tcx hir::PathSegment<'tcx>) {
        self.resolved(segment.ident, segment.res, segment.hir_id.owner);
        intravisit::walk_path_segment(self, segment);
    }

    fn visit_qpath(&mut self, qpath: &'tcx hir::QPath<'tcx>, id: HirId, _: Span) {
        if let hir::QPath::TypeRelative(_, segment) = qpath
            && let Some(typeck) = self.typeck
            && let Some(def) = typeck.type_dependent_def_id(id)
        {
            let target = Target::Def(self.def(def));
            self.reference(segment.ident, target, id.owner);
        }
        intravisit::walk_qpath(self, qpath, id);
    }

    fn visit_pat(&mut self, pat: &'tcx hir::Pat<'tcx>) {
        if let hir::PatKind::Binding(_, id, ident, _) = pat.kind
            && let Some(ty) = self.typeck.and_then(|typeck| typeck.node_type_opt(id))
            && !self.binding.contains_key(&id)
            && let Some(place) = self.place(ident, true)
        {
            let next = self.bindings.len() as u32;
            let index = *self.placed.entry(place).or_insert(next);
            if index == next {
                let ty = (!ty.references_error()).then(|| with_forced_trimmed_paths!(ty.to_string()));
                self.bindings.push((place, ty.unwrap_or_default()));
            }
            self.binding.insert(id, index);
        }
        intravisit::walk_pat(self, pat);
    }

    fn visit_expr(&mut self, expr: &'tcx hir::Expr<'tcx>) {
        let owner = expr.hir_id.owner;
        match expr.kind {
            hir::ExprKind::Call(callee, _) => {
                if let hir::ExprKind::Path(qpath) = &callee.kind {
                    let segment = match qpath {
                        hir::QPath::Resolved(_, path) => path.segments.last(),
                        hir::QPath::TypeRelative(_, segment) => Some(*segment),
                    };
                    if let Some(place) = segment.and_then(|segment| self.place(segment.ident, true)) {
                        self.calls.insert(place);
                    }
                }
            }
            hir::ExprKind::MethodCall(segment, ..) => {
                if let Some(def) = self.typeck.and_then(|typeck| typeck.type_dependent_def_id(expr.hir_id)) {
                    let target = Target::Def(self.def(def));
                    if let Some(place) = self.place(segment.ident, true) {
                        self.calls.insert(place);
                    }
                    self.reference(segment.ident, target, owner);
                }
            }
            hir::ExprKind::Field(base, ident) => {
                if let Some(typeck) = self.typeck
                    && let Some(index) = typeck.opt_field_index(expr.hir_id)
                    && let Some(ty) = typeck.expr_ty_adjusted_opt(base)
                    && let ty::Adt(adt, _) = ty.kind()
                    && (adt.is_struct() || adt.is_union())
                    && let Some(field) = adt.non_enum_variant().fields.get(index)
                {
                    let target = Target::Def(self.def(field.did));
                    self.reference(ident, target, owner);
                }
            }
            hir::ExprKind::Struct(qpath, fields, _) => {
                // A struct or a union has one variant, also through `Self` or a type alias. `variant_of_res` stops the
                // compiler for a resolution other than a variant.
                let res = self.typeck.map(|typeck| typeck.qpath_res(qpath, expr.hir_id));
                if let Some(typeck) = self.typeck
                    && let Some(ty) = typeck.expr_ty_opt(expr)
                    && let ty::Adt(adt, _) = ty.kind()
                    && let Some(variant) = match res {
                        _ if adt.is_struct() || adt.is_union() => Some(adt.non_enum_variant()),
                        Some(res @ Res::Def(DefKind::Variant, _)) => Some(adt.variant_of_res(res)),
                        _ => None,
                    }
                {
                    for field in fields.iter().filter(|field| !field.is_shorthand) {
                        if let Some(index) = typeck.opt_field_index(field.hir_id)
                            && let Some(def) = variant.fields.get(index)
                        {
                            let target = Target::Def(self.def(def.did));
                            self.reference(field.ident, target, owner);
                        }
                    }
                }
            }
            _ => {}
        }
        intravisit::walk_expr(self, expr);
    }
}

/// The state encoding of Subrosa.
struct Writer(Vec<u8>);

impl Writer {
    fn u64(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.0.push(value.to_le_bytes()[0] | 0x80);
            value >>= 7;
        }
        self.0.push(value.to_le_bytes()[0]);
    }

    fn str(&mut self, text: &str) {
        self.u64(text.len() as u64);
        self.0.extend_from_slice(text.as_bytes());
    }

    fn place(&mut self, place: Option<Place>) {
        match place {
            None => self.0.push(0),
            Some((file, start, length)) => {
                self.0.push(1);
                for value in [file, start, length] {
                    self.u64(u64::from(value));
                }
            }
        }
    }
}

struct Backend(Box<dyn CodegenBackend>);

impl CodegenBackend for Backend {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn target_cpu(&self, sess: &Session) -> String {
        self.0.target_cpu(sess)
    }
    fn codegen_crate<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Box<dyn Any> {
        self.0.codegen_crate(tcx)
    }
    #[cfg(version("1.102"))]
    fn join_codegen(
        &self,
        ongoing: Box<dyn Any>,
        sess: &Session,
        incr: Option<&mut IncrCompSession>,
        info: &CrateInfo,
    ) -> CompiledModules {
        self.0.join_codegen(ongoing, sess, incr, info)
    }
    #[cfg(not(version("1.102")))]
    fn join_codegen(
        &self,
        ongoing: Box<dyn Any>,
        sess: &Session,
        incr: Option<&IncrCompSession>,
        outputs: &OutputFilenames,
        info: &CrateInfo,
    ) -> (CompiledModules, WorkProductMap) {
        self.0.join_codegen(ongoing, sess, incr, outputs, info)
    }
    #[cfg(version("1.102"))]
    fn init(&mut self, sess: &EarlySession) -> (CodegenBackendInit, TargetConfig) {
        self.0.init(sess)
    }
    #[cfg(not(version("1.102")))]
    fn init(&mut self, sess: &EarlySession) -> CodegenBackendInit {
        self.0.init(sess)
    }
    #[cfg(not(version("1.102")))]
    fn target_config(&self, sess: &EarlySession) -> TargetConfig {
        self.0.target_config(sess)
    }
    #[cfg(not(version("1.102")))]
    fn print_pass_timings(&self) {
        self.0.print_pass_timings()
    }
    #[cfg(not(version("1.102")))]
    fn print_statistics(&self) {
        self.0.print_statistics()
    }
    #[cfg(not(version("1.102")))]
    fn print_statistics_json(&self) -> String {
        self.0.print_statistics_json()
    }
    fn print(&self, req: &PrintRequest, out: &mut String, sess: &Session) {
        self.0.print(req, out, sess)
    }
    fn supported_crate_types(&self, sess: &Session) -> Vec<CrateType> {
        self.0.supported_crate_types(sess)
    }
    fn print_passes(&self) {
        self.0.print_passes()
    }
    fn print_version(&self) {
        self.0.print_version()
    }
    fn has_zstd(&self) -> bool {
        self.0.has_zstd()
    }
    fn has_mnemonic(&self, sess: &Session, mnemonic: &str) -> bool {
        self.0.has_mnemonic(sess, mnemonic)
    }
    fn metadata_loader(&self) -> Box<MetadataLoaderDyn> {
        self.0.metadata_loader()
    }
    fn provide(&self, providers: &mut Providers) {
        self.0.provide(providers);
        #[cfg(version("1.102"))]
        let query = &mut providers.queries.required_analysis;
        #[cfg(not(version("1.102")))]
        let query = &mut providers.queries.analysis;
        ANALYSIS.get_or_init(|| *query);
        *query = analysis;
    }
    #[cfg(version("1.102"))]
    fn post_codegen_metrics(&self, sess: &Session, outputs: &OutputFilenames) {
        self.0.post_codegen_metrics(sess, outputs)
    }
    fn link(
        &self,
        sess: &Session,
        modules: CompiledModules,
        info: CrateInfo,
        metadata: EncodedMetadata,
        outputs: &OutputFilenames,
    ) {
        self.0.link(sess, modules, info, metadata, outputs)
    }
}

/// The entry that rustc calls when `-Zcodegen-backend` names this library.
#[unsafe(no_mangle)]
fn __rustc_codegen_backend() -> Box<dyn CodegenBackend> {
    Box::new(Backend(rustc_codegen_llvm::LlvmCodegenBackend::new()))
}
