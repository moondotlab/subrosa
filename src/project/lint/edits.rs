//! Match one Clippy proposal to a checked replacement on the same crate root. Never persist permission to write.

use std::{
    collections::BTreeMap,
    path::{Component, Path},
    sync::Arc,
};

use crate::{
    digest::B3,
    engine::Reads,
    exec::Named,
    format::rustc::Reported,
    sys::fs::{normal, slashed},
};
use rsc_lint::{
    analysis::{Analysis, Input},
    clippy::{GET_FIRST, GET_LAST_WITH_LEN, ITER_NEXT_SLICE, element_access},
};

/// One entry per affected compilation. An absent proof cannot authorize an edit.
pub(crate) type Checked = BTreeMap<usize, Option<Edits>>;

#[derive(Debug)]
pub(crate) struct Edits {
    file: String,
    base: B3,
    unit: B3,
    invocation: B3,
    replacements: BTreeMap<(u64, u64), Candidate>,
}

#[derive(Debug)]
struct Candidate {
    rule: &'static str,
    replacement: String,
    rejected_shared_borrow: Option<String>,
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

/// Additional facts are necessary only for the three method rewrites.
pub(crate) fn required(report: &Reported) -> bool {
    matches!(report.code(), Some(GET_FIRST | GET_LAST_WITH_LEN | ITER_NEXT_SLICE))
}

/// A source outside this crate root needs module and expansion facts that this analysis cannot establish.
pub(crate) async fn check(
    reader: &mut impl Reads,
    root: &Path,
    named: &Named,
    unit: B3,
    invocation: B3,
) -> Option<Edits> {
    if named.source.is_some() {
        return None;
    }
    let file = normal(&Path::new(&named.dir).join(&named.path));
    if !matches!(file.components().next(), Some(Component::Normal(_))) {
        return None;
    }
    let bytes = reader.read(&root.join(&file)).await.ok()??;
    let tree = rsc_syntax::parse(&bytes, super::syntax(named.edition));
    let input = Input {
        unit: unit.as_bytes(),
        context: invocation.as_bytes(),
        tree: &tree,
    };
    let facts = Analysis::new(input).ok()?;
    let methods = facts.methods(input).ok()?;
    let mut replacements = BTreeMap::new();
    for node in tree.root().descendants() {
        if let Ok(Some(hit)) = element_access(node, methods)
            && let Some(text) = hit.suggestion()
        {
            let r = node.range();
            replacements.insert(
                (u64::try_from(r.start).ok()?, u64::try_from(r.end).ok()?),
                Candidate {
                    rule: hit.rule,
                    replacement: text,
                    rejected_shared_borrow: hit.rejected_shared_borrow(),
                },
            );
        }
    }
    Some(Edits {
        file: slashed(&file),
        base: B3::of(&bytes),
        unit,
        invocation,
        replacements,
    })
}

impl Edits {
    /// The final write also requires every recorded compile to agree on the exact source digest.
    pub(crate) fn matches(&self, unit: B3, invocation: B3, files: &[(String, B3)]) -> bool {
        self.unit == unit
            && self.invocation == invocation
            && files
                .iter()
                .any(|(file, base)| file == &self.file && *base == self.base)
    }

    pub(crate) fn verify(&self, report: &Reported) -> Option<Verified> {
        if !required(report) {
            return None;
        }
        let groups = report.proposals();
        let [group] = groups.as_slice() else { return None };
        let [edit] = group.as_slice() else { return None };
        let span = &edit.span;
        let candidate = self.replacements.get(&(span.start, span.end))?;
        if candidate.rule != report.code()?
            || slashed(Path::new(&span.file)) != self.file
            || report.primary().as_ref() != Some(span)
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
