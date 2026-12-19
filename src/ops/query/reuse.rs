//! The most recent test selection in this workspace. The report is output only.
//! A historical query never consults the current inputs or authorizes a pass.

use super::{Answer, Request, Session};
use crate::{
    diagnostic::Diagnostic,
    exec::{Case, CaseReport, Report, Tested, reuse::Reason},
    format::json::{self, Writer},
    project::Selector,
    sys::{fs, rt},
};
use std::{borrow::Cow, collections::BTreeMap, io, path::PathBuf};

const REPORT: &str = "test reuse";
const LIMIT: usize = crate::format::MAX_BYTES;

#[derive(Default)]
pub(crate) struct Summary {
    pub(crate) cases: [usize; 6],
    pub(crate) reused: usize,
    pub(crate) executed: usize,
    pub(crate) candidates: usize,
    pub(crate) fresh: usize,
    pub(crate) verified: usize,
    pub(crate) differed: usize,
    pub(crate) reasons: BTreeMap<Reason, usize>,
}

impl Summary {
    pub(crate) fn selected(&self) -> usize {
        self.cases.iter().sum::<usize>() - self.cases[Case::Filtered as usize]
    }

    pub(crate) fn add(&mut self, case: &CaseReport<'_>) {
        self.cases[case.outcome as usize] += 1;
        if case.origin.is_some() {
            self.reused += 1;
            return;
        }
        let ran = matches!(case.outcome, Case::Passed | Case::Failed);
        self.executed += usize::from(ran);
        if case.decision.execution == Reason::Verify && case.outcome != Case::Ignored {
            self.candidates += 1;
            self.fresh += usize::from(ran);
            if let Some(verified) = case.verified {
                self.verified += 1;
                self.differed += usize::from(verified.differed.is_some());
            }
        }
        if ran {
            let reason = match case.decision.execution {
                Reason::Untraced => case.decision.previous,
                Reason::History | Reason::NoResult
                    if case.outcome == Case::Passed && case.result() != Reason::Eligible =>
                {
                    case.result()
                }
                reason => reason,
            };
            *self.reasons.entry(reason).or_default() += 1;
        }
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        for (name, count) in [
            ("selected", self.selected()),
            ("reused", self.reused),
            ("executed", self.executed),
            ("candidates", self.candidates),
            ("fresh", self.fresh),
            ("matched", self.verified - self.differed),
            ("verified", self.verified),
            ("differed", self.differed),
            ("unconfirmed", self.candidates - self.verified),
            ("excluded", self.selected() - self.candidates - self.reused),
        ] {
            w.key(name);
            w.u64(count as u64);
        }
        w.key("executed_by_reason");
        w.object_start();
        for (reason, count) in &self.reasons {
            w.key(reason.id());
            w.u64(*count as u64);
        }
        w.object_end();
    }
}

fn write(w: &mut Writer, run: &Tested, case: &CaseReport<'_>, operation: &str, profile: &str, verifying: bool) {
    for (key, text) in [
        ("type", "reuse"),
        ("operation", operation),
        ("profile", profile),
        ("package", &run.package),
        ("kind", run.harness.kind(run.kind)),
        ("crate", run.shown()),
        ("name", case.name),
        (
            "scope",
            if run.shared_process {
                "shared"
            } else {
                run.harness.as_str()
            },
        ),
        ("outcome", case.outcome.as_str()),
    ] {
        w.key(key);
        w.string(text);
    }
    decision(w, case, verifying);
}

pub(crate) fn decision(w: &mut Writer, case: &CaseReport<'_>, verifying: bool) {
    let verification = match case.verified {
        Some(comparison) if comparison.differed.is_some() => "differed",
        Some(_) => "matched",
        None if !verifying => "not-requested",
        None if case.outcome == Case::Unstarted => "not-run",
        None if case.decision.execution == Reason::Verify && case.outcome != Case::Ignored => "unconfirmed",
        None => "excluded",
    };
    for (key, text) in [
        ("previous", case.decision.previous.id()),
        (
            "execution",
            match case.outcome {
                Case::Passed | Case::Failed => case.decision.execution.id(),
                _ => case.result().id(),
            },
        ),
        ("result", case.result().id()),
        ("verification", verification),
    ] {
        w.key(key);
        w.string(text);
    }
    w.key("recorded");
    match case.decision.recorded {
        Some(recorded) => w.string(recorded.id()),
        None => w.null(),
    }
    w.key("input");
    match &case.decision.input {
        Some(name) => w.string(name),
        None => w.null(),
    }
}

/// Keep a single bounded copy of the command's JSON Lines output beside its event logs.
fn snapshot(report: &Report, profile: &str) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut w = Writer::new();
    let mut counts = Summary::default();
    if let Some(tests) = &report.tests {
        for (_, run) in &tests.ran {
            for case in run.reports().filter(|case| case.outcome != Case::Filtered) {
                counts.add(&case);
                json::line(&mut bytes, &mut w, |w| {
                    write(w, run, &case, &report.log.operation, profile, tests.verify_reuse)
                })?;
                if bytes.len() > LIMIT {
                    return Err(io::Error::other("test reuse report exceeds 64 MiB"));
                }
            }
        }
    }
    json::line(&mut bytes, &mut w, |w| {
        w.key("type");
        w.string("reuse-summary");
        for outcome in [Case::Ignored, Case::Unstarted, Case::Omitted] {
            w.key(outcome.as_str());
            w.u64(counts.cases[outcome as usize] as u64);
        }
        counts.write(w);
    })?;
    Ok(bytes)
}

pub(super) async fn publish(runtime: &rt::Context, dir: PathBuf, report: &Report, profile: &str) -> Option<Diagnostic> {
    let tests = report.tests.as_ref()?;
    if tests.class != crate::exec::Class::Shared || tests.fuzz.is_some() || tests.bundle.is_some() {
        return None;
    }
    let bytes = snapshot(report, profile);
    let size = bytes.as_ref().map_or(0, Vec::len);
    let save = move || match bytes {
        Ok(bytes) if bytes.len() <= LIMIT => fs::keep_fetched(&dir, REPORT, &bytes).map(drop),
        _ => {
            fs::keep_fetched(&dir, REPORT, &[])?;
            Err(io::Error::other("test reuse report exceeds 64 MiB"))
        }
    };
    runtime
        .blocking(size, save)
        .await
        .err()
        .map(|error| Diagnostic::warning("SR5082", format!("cannot save the test reuse report: {error}")))
}

pub(crate) struct Explanation<'a> {
    pub(crate) operation: Cow<'a, str>,
    pub(crate) profile: Cow<'a, str>,
    pub(crate) package: Cow<'a, str>,
    pub(crate) kind: Cow<'a, str>,
    pub(crate) krate: Cow<'a, str>,
    pub(crate) name: Cow<'a, str>,
    pub(crate) scope: Cow<'a, str>,
    pub(crate) outcome: Cow<'a, str>,
    pub(crate) previous: Reason,
    pub(crate) execution: Reason,
    pub(crate) result: Reason,
    pub(crate) verification: Cow<'a, str>,
    pub(crate) recorded: Option<Reason>,
    pub(crate) input: Option<Cow<'a, str>>,
}

impl<'a> Explanation<'a> {
    pub(crate) fn read(line: &'a [u8]) -> Option<Self> {
        let mut r = json::object(line)?;
        let mut text = |key: &str| {
            (r.next_key()?? == key)
                .then(|| r.next_string::<Cow<'_, str>>())
                .flatten()
        };
        if text("type")? != "reuse" {
            return None;
        }
        let entry = Self {
            operation: text("operation")?,
            profile: text("profile")?,
            package: text("package")?,
            kind: text("kind")?,
            krate: text("crate")?,
            name: text("name")?,
            scope: text("scope")?,
            outcome: text("outcome")?,
            previous: Reason::read(&text("previous")?)?,
            execution: Reason::read(&text("execution")?)?,
            result: Reason::read(&text("result")?)?,
            verification: text("verification")?,
            recorded: match (r.next_key()?? == "recorded").then(|| r.next_nullable::<Cow<'_, str>>())?? {
                Some(id) => Some(Reason::read(&id)?),
                None => None,
            },
            input: (r.next_key()?? == "input").then(|| r.next_nullable())??,
        };
        (r.next_key()?.is_none() && r.next_event().ok()?.is_none()).then_some(entry)
    }
}

pub(crate) fn missing() -> Diagnostic {
    Diagnostic::error("SR5082", "no complete test reuse report for this workspace")
        .help("run `sr test` with the same store and workspace")
}

fn select(bytes: Vec<u8>, selector: Option<Selector>) -> Result<Vec<u8>, Diagnostic> {
    if bytes.is_empty() {
        return Err(missing());
    }
    let Some(selector) = selector else { return Ok(bytes) };
    let mut found = None;
    for line in json::lines(&bytes) {
        if json::record_type(line.bytes).as_deref() == Some("reuse-summary") {
            break;
        }
        let case = Explanation::read(line.bytes).ok_or_else(missing)?;
        if selector.takes(&[((&case.package, &case.krate, &case.kind), Some(&case.name))]) {
            if found.is_some() {
                return Err(Diagnostic::error("SR5083", "more than one recorded test matches")
                    .help("specify `package:NAME crate:NAME kind:KIND test:FULL_NAME`"));
            }
            found = Some(line.bytes);
        }
    }
    let Some(line) = found else {
        return Err(Diagnostic::error("SR5083", "no test in the last selection matches")
            .help("check the selector or list the selection with `sr why reuse`"));
    };
    Ok([line, b"\n"].concat())
}

pub(crate) async fn last(runtime: &rt::Context, request: &Request<'_>, selector: Option<Selector>) -> Answer<Vec<u8>> {
    Session::stored(runtime, request, "explain test reuse", async |_, root, store| {
        let dir = store.join("state").join(crate::store::workspace(&root.dir));
        runtime
            .blocking(LIMIT, move || {
                let bytes = fs::fetched(&dir, REPORT, LIMIT).ok_or_else(missing)?;
                select(bytes, selector)
            })
            .await
            .map_err(|error| vec![error])
    })
    .await
}
