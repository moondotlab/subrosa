//! Match one Clippy proposal to a checked replacement on the same physical source. Never persist permission to write.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
    sync::Arc,
};

use super::{RustSources, modules};
use crate::{
    digest::B3,
    engine::Reads,
    exec::Named,
    format::{cfg::Condition, rustc::Reported},
    plan::{self, Plan, Request, Units},
    project::Root,
    sys::fs::{normal, slashed},
};
use rsc_lint::{
    Limits,
    analysis::{Analysis, Input, Module},
    clippy::{GET_FIRST, GET_LAST_WITH_LEN, ITER_NEXT_SLICE, MethodEdit, method_edit},
};
use rsc_syntax::{NodeKind, SyntaxNode};

/// One entry per affected compilation. An absent proof cannot authorize an edit.
pub(crate) type Checked = BTreeMap<usize, Option<Edits>>;

#[derive(Debug)]
pub(crate) struct Edits {
    unit: B3,
    invocation: B3,
    files: BTreeMap<String, Source>,
}

#[derive(Debug)]
struct Source {
    base: B3,
    replacements: BTreeMap<(usize, usize), MethodEdit>,
}

/// One exact proposal or the verified correction of a lost mutable borrow.
#[derive(Clone, Debug)]
pub(crate) enum Verified {
    Exact,
    Mutable(Arc<Correction>),
}

#[derive(Debug)]
pub(crate) struct Correction {
    pub(crate) original: String,
    pub(crate) edit: crate::format::rustc::Edit,
}

/// Use the same selection for analysis, replay and review. A driver proposal alone cannot establish safety.
pub(crate) fn required(report: &Reported) -> bool {
    report.code().and_then(risk).is_some()
}

pub(crate) fn risk(code: &str) -> Option<&'static str> {
    Some(match code {
        GET_FIRST => "the replacement can select another method or remove a comment",
        GET_LAST_WITH_LEN => "the replacement can remove a length check, a panic or a receiver evaluation",
        ITER_NEXT_SLICE => "the replacement can skip a bounds check, change mutability or select another method",
        "clippy::iter_nth_zero" => "next can bypass a custom nth implementation or remove a comment",
        "clippy::iter_skip_next" | "clippy::filter_next" => {
            "borrowing the iterator can delay its destructor or change which methods run"
        }
        "clippy::iter_nth" | "clippy::iter_count" => {
            "the replacement can change the collection method, borrow or comments"
        }
        "clippy::bytes_count_to_len" | "clippy::bytes_nth" | "clippy::needless_as_bytes" => {
            "the replacement can change byte access or remove a comment"
        }
        "clippy::sliced_string_as_bytes" => "byte indexing can remove a UTF-8 boundary check",
        "clippy::iter_skip_zero" => "the replacement can skip the first item",
        "clippy::iterator_step_by_zero" => "a different step changes iteration",
        _ => return None,
    })
}

/// Decode the plan on replay only when an import can depend on it.
pub(crate) enum Context<'a> {
    Live(&'a Units, usize),
    Replay(&'a Root, &'a Request, usize),
}

struct Settings {
    features: BTreeSet<String>,
    harness: bool,
}

impl Context<'_> {
    async fn settings(self, reader: &mut impl Reads, id: B3) -> Option<Settings> {
        let saved;
        let (units, index) = match self {
            Self::Live(units, index) => (units, index),
            Self::Replay(root, request, index) => {
                saved = reader.get::<Plan>(&Plan::key(root, request)).await.ok()?;
                (&*saved, index)
            }
        };
        // Lowering emits the features and --test of this unit. A script or extra flag can add more cfg values.
        let unit = units.units.get(index)?;
        if unit.id != id
            || !unit.cfg.is_empty()
            || !units.codegen.get(unit.codegen.index())?.rustflags.is_empty()
            || unit.inputs.iter().any(|input| matches!(input, plan::Input::Run(_)))
        {
            return None;
        }
        let names = reader.names().read();
        Some(Settings {
            features: unit
                .features
                .iter()
                .map(|&(name, _)| names.text(name).to_owned())
                .collect(),
            harness: unit.harness,
        })
    }
}

impl Settings {
    fn active(&self, attr: SyntaxNode<'_>) -> Option<bool> {
        // The Cargo grammar reads a quoted value literally. Rust can decode escapes and raw identifiers.
        let text = str::from_utf8(attr.text())
            .ok()?
            .strip_prefix("#[")?
            .strip_suffix(']')?
            .trim();
        if text.contains(['\\', '\r']) || text.contains("r#") {
            return None;
        }
        let condition @ Condition::Cfg(_) = Condition::parse(text).ok()? else {
            return None;
        };
        condition.holds("", &|name, value| match (name, value) {
            ("feature", Some(name)) => Some(self.features.contains(name)),
            ("test", None) => Some(self.harness),
            _ => None,
        })
    }
}

/// Check only authored calls in one complete crate. A missing or ambiguous module leaves all proposals for review.
pub(crate) async fn check(
    reader: &mut impl Reads,
    root: &Path,
    named: &Named,
    unit: B3,
    invocation: B3,
    context: Context<'_>,
) -> Option<Edits> {
    if named.source.is_some() {
        return None;
    }
    let dir = normal(Path::new(&named.dir));
    let file = normal(&dir.join(&named.path));
    if !matches!(file.components().next(), Some(Component::Normal(_))) || !file.starts_with(&dir) {
        return None;
    }
    let bytes = reader.read(&root.join(&file)).await.ok()??;
    let tree = rsc_syntax::parse(&bytes, super::syntax(named.edition));
    let input = Input {
        unit: unit.as_bytes(),
        context: invocation.as_bytes(),
        tree: &tree,
    };
    let mut paths = vec![file];
    let mut storage = Vec::new();
    let mut children = Vec::new();
    // A single-file crate needs no package listing. Each retained tree borrows one stable slot.
    if tree.root().descendants().any(|node| {
        node.kind() == NodeKind::Item && node.text().ends_with(b";") && modules::module_name(node).is_some()
    }) {
        let sources = reader.get::<RustSources>(&root.join(&dir)).await.ok()?;
        let mut links = modules::Links::new(&dir, &sources);
        links.add(&paths[0], &tree, modules::module_dir(&paths[0], true)).ok()?;
        let limits = Limits::default();
        storage.resize(sources.len().min(limits.findings), None);
        let mut slots = storage.iter_mut();
        // Charge one work unit per byte before retaining additional syntax trees for this action.
        let mut remaining = limits.work;
        while let Some((parent, declarations)) = links.next() {
            for (start, path, base) in declarations {
                let bytes = slots.next()?.insert(reader.read(&root.join(&path)).await.ok()??);
                remaining = remaining.checked_sub(bytes.len())?;
                let child = rsc_syntax::parse(bytes, tree.edition());
                links.add(&path, &child, base).ok()?;
                children.push((parent, start, child));
                paths.push(path);
            }
        }
    }
    let modules = children
        .iter()
        .map(|(parent, start, tree)| Module {
            parent: *parent,
            declaration: *start,
            tree,
        })
        .collect::<Vec<_>>();
    let conditional = std::iter::once(&tree)
        .chain(modules.iter().map(|m| m.tree))
        .any(|file| {
            file.root().descendants().any(|node| {
                node.kind() == NodeKind::Attribute
                    && node
                        .child_nodes()
                        .any(|n| n.kind() == NodeKind::Path && n.text() == b"cfg")
            })
        });
    let settings = if conditional {
        context.settings(reader, unit).await
    } else {
        None
    };
    let active = |attr| settings.as_ref().and_then(|s| s.active(attr));
    let mut files = BTreeMap::new();
    Analysis::linked(input, &modules, active, |id, node, methods| {
        let mut replacements = BTreeMap::new();
        for call in node.descendants() {
            if let Ok(Some(edit)) = method_edit(call, methods) {
                replacements.insert((edit.range.start, edit.range.end), edit);
            }
        }
        files.insert(
            slashed(&paths[id]),
            Source {
                base: B3::of(node.source()),
                replacements,
            },
        );
    })
    .ok()?;
    Some(Edits {
        unit,
        invocation,
        files,
    })
}

impl Edits {
    /// A reexport in a file with no proposal can still change the edit in another file.
    pub(crate) fn matches(&self, unit: B3, invocation: B3, files: &[(String, B3)]) -> bool {
        if self.unit != unit || self.invocation != invocation {
            return false;
        }
        let mut seen = BTreeSet::new();
        for (path, digest) in files {
            if let Some(source) = self.files.get(path) {
                if source.base != *digest {
                    return false;
                }
                seen.insert(path);
            }
        }
        seen.len() == self.files.len()
    }

    pub(crate) fn verify(&self, report: &Reported) -> Option<Verified> {
        if !required(report) {
            return None;
        }
        let groups = report.proposals();
        let [group] = groups.as_slice() else { return None };
        let [edit] = group.as_slice() else { return None };
        let span = &edit.span;
        let candidate = self
            .files
            .get(&slashed(Path::new(&span.file)))?
            .replacements
            .get(&(usize::try_from(span.start).ok()?, usize::try_from(span.end).ok()?))?;
        let primary = report.primary()?;
        if candidate.rule != report.code()?
            || primary.file != span.file
            || usize::try_from(primary.start).ok()? != candidate.primary.start
            || usize::try_from(primary.end).ok()? != candidate.primary.end
            || (candidate.primary == candidate.range && primary != *span)
        {
            return None;
        }
        if candidate.replacement == edit.replacement {
            return Some(Verified::Exact);
        }
        // Retire the exception automatically when the driver proposes the correct mutable borrow.
        if candidate.rule == ITER_NEXT_SLICE && candidate.rejected_shared_borrow.as_ref() == Some(&edit.replacement) {
            let mut edit = edit.clone();
            let original = std::mem::replace(&mut edit.replacement, candidate.replacement.clone());
            return Some(Verified::Mutable(Arc::new(Correction { original, edit })));
        }
        None
    }
}
