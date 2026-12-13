//! A native expectation on a module declaration can cover a child file.
//! Only an active expectation requires this traversal. Capture both possible names before selecting a child.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use rsc_lint::{Limits, ModuleError};
use rsc_syntax::{Element, Kind, NodeKind, SyntaxTree};

use super::{File, Policy};
use crate::{
    diagnostic::Diagnostic,
    digest::B3,
    engine::{Cx, Failure, inputs::FileDigest},
};

/// Find direct module declarations. The evaluator rejects a missing link, including one inside
/// unsupported syntax. Never guess which source a path attribute selects.
fn children(tree: &SyntaxTree<'_>, base: &Path) -> Vec<(usize, PathBuf)> {
    let mut children = Vec::new();
    for item in tree
        .root()
        .child_nodes()
        .filter(|item| item.kind() == NodeKind::Item && item.text().ends_with(b";"))
    {
        let mut words = item.children().filter_map(|element| match element {
            Element::Token(Kind::Keyword | Kind::Ident | Kind::RawIdent, range) => Some(&tree.source()[range]),
            _ => None,
        });
        if words.find(|word| *word != b"unsafe") != Some(b"mod") {
            continue;
        }
        let Some(name) = words.next().and_then(|bytes| str::from_utf8(bytes).ok()) else {
            continue;
        };
        if item
            .child_nodes()
            .filter(|node| node.kind() == NodeKind::Attribute)
            .any(|attr| attr.tokens().any(|(_, range)| &tree.source()[range] == b"path"))
        {
            continue;
        }
        children.push((item.range().start, base.join(name.strip_prefix("r#").unwrap_or(name))));
    }
    children
}

impl Policy<'_> {
    pub(super) async fn linked(
        &self,
        cx: &mut Cx<'_>,
        root: &Path,
        file: &Path,
        digest: B3,
        tree: &SyntaxTree<'_>,
        crate_root: bool,
    ) -> Result<Vec<File>, Failure> {
        let failure = |path: &Path, message: String| {
            vec![Diagnostic::error(
                "SR8102",
                format!("cannot check `{}` ({message})", path.display()),
            )]
        };
        let prepare = |path: &Path, tree: &SyntaxTree<'_>| {
            self.rules
                .prepare_module(tree, Limits::default().work)
                .map_err(|error| super::incomplete(path, error))
        };
        let mut modules = vec![prepare(file, tree)?];
        let mut files = vec![(file.to_path_buf(), digest, Vec::new())];
        let mut seen = BTreeSet::from([file.to_path_buf()]);
        let mut links = BTreeMap::new();
        let base = if crate_root || file.ends_with("mod.rs") {
            file.parent().unwrap_or_else(|| Path::new("")).to_owned()
        } else {
            file.with_extension("")
        };
        let mut pending = vec![(0, children(tree, &base))];
        // Each new file consumes a slot in the bounded module set. The evaluator also bounds traversal work.
        while let Some((parent, declarations)) = pending.pop() {
            for (start, child) in declarations {
                let flat = child.with_extension("rs");
                let nested = child.join("mod.rs");
                let path = match (
                    cx.get::<FileDigest>(&root.join(&flat)).await?.is_some(),
                    cx.get::<FileDigest>(&root.join(&nested)).await?.is_some(),
                ) {
                    (true, false) => flat,
                    (false, true) => nested,
                    _ => {
                        return Err(failure(
                            &files[parent].0,
                            format!(
                                "expected exactly one of `{}` and `{}`",
                                flat.display(),
                                nested.display()
                            ),
                        ));
                    }
                };
                if !seen.insert(path.clone()) || seen.len() > Limits::default().findings {
                    return Err(failure(&path, "repeated module or module limit".to_owned()));
                }
                let Some((digest, source)) = cx.take_hashed(&root.join(&path)).await? else {
                    return Err(failure(&path, "missing module source".to_owned()));
                };
                let child_tree = rsc_syntax::parse(&source, tree.edition());
                let id = modules.len();
                modules.push(prepare(&path, &child_tree)?);
                pending.push((id, children(&child_tree, &child)));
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
                ModuleError::Unprepared(_) => failure(file, "missing module inputs".to_owned()),
            })?;
        for (&id, findings) in checked.findings() {
            files[id].2.extend(findings.iter().map(|finding| self.hit(finding)));
        }
        Ok(files)
    }
}
