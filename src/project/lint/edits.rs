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
    clippy::{GET_FIRST, GET_LAST_WITH_LEN, ITER_NEXT_SLICE, MethodEdit, method_edit},
};

/// One entry per affected compilation. An absent proof cannot authorize an edit.
pub(crate) type Checked = BTreeMap<usize, Option<Edits>>;

#[derive(Debug)]
pub(crate) struct Edits {
    file: String,
    base: B3,
    unit: B3,
    invocation: B3,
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
        if let Ok(Some(edit)) = method_edit(node, methods) {
            replacements.insert((edit.range.start, edit.range.end), edit);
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
        let candidate = self
            .replacements
            .get(&(usize::try_from(span.start).ok()?, usize::try_from(span.end).ok()?))?;
        let primary = report.primary()?;
        if candidate.rule != report.code()?
            || slashed(Path::new(&span.file)) != self.file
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
