//! A native expectation on a module declaration can cover a child file.
//! Select each child from the captured package sources. Only rsc can decide which expectations apply.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use rsc_lint::{Limits, ModuleError};
use rsc_syntax::{Element, Kind, NodeKind, SyntaxNode, SyntaxTree};

use super::{Edition, File, Policy, RustSources, syntax};
use crate::{
    diagnostic::Diagnostic,
    digest::B3,
    engine::{Cx, Failure, Query},
    sys::fs::{normal, slashed},
};

fn failure(path: &Path, message: impl std::fmt::Display) -> Failure {
    vec![Diagnostic::error(
        "SR8102",
        format!("cannot check `{}` ({message})", slashed(path)),
    )]
}

/// Only a single literal can select a file without expansion. The parser already checked the delimiters.
fn location<'a>(item: SyntaxNode<'a>, source: &[u8], file: &Path) -> Result<Option<&'a Path>, Failure> {
    let mut path = None;
    for attr in item.child_nodes().filter(|node| node.kind() == NodeKind::Attribute) {
        let mut parts = attr.child_nodes();
        let Some(name) = parts.next() else { continue };
        let invalid = || failure(file, format!("cannot determine the module path at {:?}", attr.range()));
        match name.text() {
            b"cfg_attr" | b"r#cfg_attr" => {
                // A conditional attribute starts after a comma. A qualified rule can also end in `path`.
                let mut after_comma = false;
                for (kind, range) in attr.tokens() {
                    if matches!(kind, Kind::Whitespace | Kind::LineComment(_) | Kind::BlockComment(_)) {
                        continue;
                    }
                    if after_comma && matches!(&source[range], b"path" | b"r#path") {
                        return Err(invalid());
                    }
                    after_comma = kind == Kind::Punct(b',');
                }
            }
            b"path" | b"r#path" => {
                let Some(value) = parts.next().filter(|node| node.kind() == NodeKind::Literal) else {
                    return Err(invalid());
                };
                let text = str::from_utf8(value.text()).map_err(|_| invalid())?;
                let name = if let Some(raw) = text.strip_prefix('r') {
                    let (hashes, tail) = raw.split_once('"').ok_or_else(invalid)?;
                    tail.strip_suffix(hashes).and_then(|s| s.strip_suffix('"'))
                } else {
                    text.strip_prefix('"')
                        .and_then(|s| s.strip_suffix('"'))
                        .filter(|s| !s.contains('\\'))
                };
                let name = name
                    .map(Path::new)
                    .filter(|p| p.is_relative() && !p.as_os_str().is_empty())
                    .ok_or_else(invalid)?;
                if path.replace(name).is_some() {
                    return Err(invalid());
                }
            }
            _ => {}
        }
    }
    Ok(path)
}

pub(crate) fn module_dir(file: &Path, crate_root: bool) -> PathBuf {
    if crate_root || file.ends_with("mod.rs") {
        file.parent().unwrap_or_else(|| Path::new("")).to_owned()
    } else {
        file.with_extension("")
    }
}

fn contains(sources: &[(String, PathBuf)], path: &Path) -> bool {
    let name = slashed(path);
    sources.binary_search_by(|(source, _)| source.cmp(&name)).is_ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolution {
    /// Keep each possible child. An unrelated broken tree cannot block a file selection.
    Discover,
    /// Require a unique captured source for every declaration in an active scope.
    Check,
}

pub(super) fn module_name(item: SyntaxNode<'_>) -> Option<&str> {
    let mut words = item.children().filter_map(|element| match element {
        Element::Token(Kind::Keyword | Kind::Ident | Kind::RawIdent, range) => Some(&item.source()[range]),
        _ => None,
    });
    if words.find(|word| *word != b"unsafe") != Some(b"mod") {
        return None;
    }
    str::from_utf8(words.next()?).ok()
}

/// Declaration offset, source path and the directory for its ordinary children.
pub(crate) type Children = Vec<(usize, PathBuf, PathBuf)>;

/// In a flat module file, ordinary children use the module directory. A path attribute uses the file directory.
/// Inside an inline module both use the directory selected by that module.
fn children(
    tree: &SyntaxTree<'_>,
    file: &Path,
    base: PathBuf,
    contains: &impl Fn(&Path) -> bool,
    resolution: Resolution,
) -> Result<Children, Failure> {
    let mut children = Vec::new();
    let mut bodies = vec![(tree.root(), base)];
    // Each inline body occurs once in the bounded syntax tree.
    while let Some((body, dir)) = bodies.pop() {
        let relative = if body.kind() == NodeKind::File {
            file.parent().unwrap_or_else(|| Path::new(""))
        } else {
            &dir
        };
        for item in body.child_nodes().filter(|node| node.kind() == NodeKind::Item) {
            let Some(name) = module_name(item) else { continue };
            let explicit = match location(item, tree.source(), file) {
                Ok(path) => path,
                // An unresolved path identifies no child. Report its error only when checking the declaring tree.
                Err(_) if resolution == Resolution::Discover => continue,
                Err(error) => return Err(error),
            };
            let child = match explicit {
                Some(path) => normal(&relative.join(path)),
                None => dir.join(name.strip_prefix("r#").unwrap_or(name)),
            };
            if !item.text().ends_with(b";") {
                bodies.push((item, child));
                continue;
            }
            let (path, base) = if explicit.is_some() {
                if !contains(&child) {
                    if resolution == Resolution::Discover {
                        continue;
                    }
                    return Err(failure(file, format!("`{}` is not a package source", slashed(&child))));
                }
                let base = child.parent().unwrap_or_else(|| Path::new("")).to_owned();
                (child, base)
            } else {
                let flat = child.with_extension("rs");
                let nested = child.join("mod.rs");
                match (contains(&flat), contains(&nested)) {
                    (true, false) => (flat, child),
                    (false, true) => (nested, child),
                    (false, false) if resolution == Resolution::Discover => continue,
                    (true, true) if resolution == Resolution::Discover => {
                        children.push((item.range().start, flat, child.clone()));
                        (nested, child)
                    }
                    _ => {
                        return Err(failure(
                            file,
                            format!(
                                "expected exactly one of `{}` and `{}`",
                                slashed(&flat),
                                slashed(&nested)
                            ),
                        ));
                    }
                }
            };
            children.push((item.range().start, path, base));
        }
    }
    Ok(children)
}

/// Each child file that a `mod` declaration of `tree` can select among the sources `sources` of its package, with its
/// declaration offset and the directory of its own children. `cargo fmt` formats each of them, also one behind `cfg`.
pub(crate) fn declared(
    tree: &SyntaxTree<'_>,
    file: &Path,
    base: PathBuf,
    sources: &[(String, PathBuf)],
) -> Result<Children, Failure> {
    children(
        tree,
        file,
        base,
        &|path: &Path| contains(sources, path),
        Resolution::Discover,
    )
}

/// A path attribute can name a child anywhere in the package. Index possible owners once for all file selections.
/// The text filter only rules out impossible owners. The ordinary linked check validates every selected scope.
pub(crate) struct ModuleScopes;

impl Query for ModuleScopes {
    const NAME: &'static str = "LintModuleScopes";
    type Key = (PathBuf, Edition, Vec<(PathBuf, Edition)>);
    type Value = Vec<(PathBuf, Vec<PathBuf>)>;

    async fn compute(cx: &mut Cx<'_>, (dir, edition, roots): &Self::Key) -> Result<Self::Value, Failure> {
        let sources = cx.get::<RustSources>(dir).await?;
        let captured = |path: &Path| contains(&sources, path);
        let mut scopes = Vec::new();
        let mut remaining = Limits::default().findings;
        for (_, path) in sources.iter() {
            let Some(bytes) = cx.take(path).await? else { continue };
            if !str::from_utf8(&bytes)
                .is_ok_and(|text| text.contains("cfg_attr") && text.contains("expect") && text.contains("mod"))
            {
                continue;
            }
            let file = path.strip_prefix(dir).expect("package source");
            let root = roots.iter().find(|(path, _)| path == file);
            let edition = syntax(root.map_or(*edition, |(_, edition)| *edition));
            let base = module_dir(file, root.is_some());
            let tree = rsc_syntax::parse(&bytes, edition);
            let mut pending = children(&tree, file, base, &captured, Resolution::Discover)?;
            let mut reachable = BTreeSet::new();
            // Each new link spends one slot. A repeated path already requires an error in the linked check.
            while let Some((_, child, base)) = pending.pop() {
                if child == file || !reachable.insert(child.clone()) {
                    continue;
                }
                remaining = remaining
                    .checked_sub(1)
                    .ok_or_else(|| failure(&child, "module limit"))?;
                let Some(bytes) = cx.take(&dir.join(&child)).await? else {
                    continue;
                };
                let tree = rsc_syntax::parse(&bytes, edition);
                pending.extend(children(&tree, &child, base, &captured, Resolution::Discover)?);
            }
            if !reachable.is_empty() {
                scopes.push((file.to_owned(), reachable.into_iter().collect()));
            }
        }
        Ok(scopes)
    }
}

/// Resolve each active declaration once. Callers assign file indices in the order they add trees.
pub(super) struct Links<'a> {
    dir: &'a Path,
    sources: &'a [(String, PathBuf)],
    seen: BTreeSet<PathBuf>,
    pending: Vec<(usize, Children)>,
}

impl<'a> Links<'a> {
    pub(super) fn new(dir: &'a Path, sources: &'a [(String, PathBuf)]) -> Self {
        Self {
            dir,
            sources,
            seen: BTreeSet::new(),
            pending: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, file: &Path, tree: &SyntaxTree<'_>, base: PathBuf) -> Result<usize, Failure> {
        let id = self.seen.len();
        if id >= Limits::default().findings || !self.seen.insert(file.to_owned()) {
            return Err(failure(file, "repeated module or module limit"));
        }
        let captured = |path: &Path| {
            path.strip_prefix(self.dir)
                .is_ok_and(|name| contains(self.sources, name))
        };
        let declarations = children(tree, file, base, &captured, Resolution::Check)?;
        if !declarations.is_empty() {
            self.pending.push((id, declarations));
        }
        Ok(id)
    }

    pub(super) fn next(&mut self) -> Option<(usize, Children)> {
        self.pending.pop()
    }
}

impl Policy<'_> {
    pub(super) async fn linked(
        &self,
        cx: &mut Cx<'_>,
        root: &Path,
        (dir, file): (&Path, &Path),
        digest: B3,
        tree: &SyntaxTree<'_>,
        crate_root: bool,
    ) -> Result<Vec<File>, Failure> {
        let sources = cx.get::<RustSources>(&root.join(dir)).await?;
        let prepare = |path: &Path, tree: &SyntaxTree<'_>| {
            self.rules
                .prepare_module(tree, Limits::default().work)
                .map_err(|error| super::incomplete(path, error))
        };
        let mut modules = vec![prepare(file, tree)?];
        let mut files = vec![(file.to_path_buf(), digest, Vec::new())];
        let mut traversal = Links::new(dir, &sources);
        let mut links = BTreeMap::new();
        traversal.add(file, tree, module_dir(file, crate_root))?;
        // Each new file consumes a slot in the bounded module set. The evaluator also bounds traversal work.
        while let Some((parent, declarations)) = traversal.next() {
            for (start, path, base) in declarations {
                let Some((digest, source)) = cx.take_hashed(&root.join(&path)).await? else {
                    return Err(failure(&path, "missing module source"));
                };
                let child_tree = rsc_syntax::parse(&source, tree.edition());
                modules.push(prepare(&path, &child_tree)?);
                let id = traversal.add(&path, &child_tree, base)?;
                files.push((path, digest, Vec::new()));
                links.insert((parent, start), id);
            }
        }
        let checked = modules[0]
            .check_linked(0, Limits::default(), |parent, range| {
                let id = *links.get(&(parent, range.start))?;
                Some((id, &modules[id]))
            })
            .map_err(|error| match error {
                ModuleError::Check { module, error } => super::incomplete(&files[module].0, error),
                ModuleError::Link { parent, range, .. } => {
                    failure(&files[parent].0, format!("cannot resolve the declaration at {range:?}"))
                }
                ModuleError::Unprepared(_) => failure(file, "missing module inputs"),
            })?;
        for (&id, findings) in checked.findings() {
            files[id].2.extend(findings.iter().map(|finding| self.hit(finding)));
        }
        Ok(files)
    }
}
