//! Check signed reviews independently of the cached lock and of any prior verification.

use super::{Session, lock::Entry};
use crate::{
    diagnostic::Diagnostic,
    digest::Sha256,
    engine::{Failure, Value},
    format::log::{
        Key, NOTE_LIMIT,
        review::{Review, criteria},
    },
    project::{self, Source, config::Machine},
    store::{self, Store},
    sys::rt,
};
use std::{io, path::Path};

const SEED: &str = "SUBROSA_REVIEW_SIGNING_KEY";

fn refused(reason: impl Into<String>) -> Diagnostic {
    Diagnostic::error("SR6022", reason.into())
}

fn read(path: &Path) -> Result<String, String> {
    store::read_note(path, NOTE_LIMIT, || {
        io::Error::other("expected a regular review file up to 64 KiB")
    })
    .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

fn current(body: &str) -> Result<Review<'_>, String> {
    let review = Review::parse(body).map_err(|e| e.0.to_owned())?;
    if !(review.observed..review.expires).contains(&crate::resolve::instant()) {
        return Err("the review has expired or starts in the future".into());
    }
    Ok(review)
}

pub(crate) fn verifier(name: &str) -> Result<String, Diagnostic> {
    store::team::verifier(SEED, name)
        .map(|key| key.to_string())
        .map_err(|e| refused(e.to_string()))
}

pub(crate) fn sign(path: &Path) -> Result<String, Diagnostic> {
    let body = read(path).map_err(refused)?;
    let review = current(&body).map_err(refused)?;
    let key = store::team::verifier(SEED, review.auditor).map_err(|e| refused(e.to_string()))?;
    let secret = store::team::seed(SEED).map_err(|e| refused(e.to_string()))?;
    let note = format!("{body}\n{}", key.line(&secret.sign(body.as_bytes()).to_bytes()));
    if !Key::single(&note) || key.open(&note) != Ok(body.as_str()) {
        return Err(refused("cannot verify the signed review"));
    }
    Ok(note)
}

#[derive(Default)]
pub(super) struct Results {
    pub(super) accepted: Vec<[Sha256; 3]>,
    pub(super) rejected: std::collections::BTreeMap<usize, String>,
}

struct Trust {
    keys: Vec<Key>,
    required: Vec<String>,
}

impl Trust {
    fn parse(text: &str, required: &[String]) -> Result<Self, Diagnostic> {
        let mut fields = text.split_ascii_whitespace();
        let approved = fields
            .next()
            .and_then(criteria)
            .ok_or_else(|| refused("start `review-trust` with sorted, comma-separated criteria"))?;
        for id in required {
            if approved.binary_search(&id.as_str()).is_err() {
                return Err(refused(format!("the machine has no review authority for `{id}`")));
            }
        }
        let mut keys = Vec::new();
        for field in fields {
            let key = Key::parse(field).map_err(|_| refused("invalid review verifier key"))?;
            if keys.len() == 32
                || !crate::format::team::namespace_name(key.name())
                || keys.iter().any(|k: &Key| k.name() == key.name())
            {
                return Err(refused("configure at most 32 distinct auditors in `review-trust`"));
            }
            keys.push(key);
        }
        if keys.is_empty() {
            return Err(refused("set at least one auditor key in `review-trust`"));
        }
        Ok(Self {
            keys,
            required: required.to_vec(),
        })
    }

    fn verify(&self, note: &str, entry: &Entry, origin: &str, archive: Sha256) -> Result<Sha256, String> {
        let name = note.split(' ').nth(1);
        let key = self
            .keys
            .iter()
            .find(|k| Some(k.name()) == name && Key::single(note))
            .ok_or("expected one signature from an approved auditor")?;
        let body = key
            .open(note)
            .map_err(|_| "the review signature does not match the auditor")?;
        let review = current(body)?;
        if review.archive != archive
            || review.package != entry.name
            || review.version != entry.version
            || review.origin != origin
        {
            return Err(format!("the signed review does not cover this archive from `{origin}`"));
        }
        for id in &self.required {
            if review.criteria.binary_search(&id.as_str()).is_err() {
                return Err(format!("the signed review lacks `{id}`"));
            }
        }
        Ok(review.evidence)
    }
}

pub(super) async fn check(
    session: &mut Session,
    runtime: &rt::Context,
    root: &Path,
    store: &Store,
    required: &[String],
    registries: &[(String, String)],
    entries: &Value<Vec<Entry>>,
) -> Result<Results, Failure> {
    let config = session
        .engine
        .get::<Machine>(runtime, &"review-trust".to_owned())
        .await?;
    let trust = Trust::parse(config.as_deref().unwrap_or_default(), required).map_err(|e| vec![e])?;
    let dir = session.engine.get::<Machine>(runtime, &"review-dir".to_owned()).await?;
    let root = root.to_owned();
    let store = store.clone();
    let entries = entries.clone();
    let registries = registries.to_vec();
    runtime
        .blocking(NOTE_LIMIT, move || {
            let dir = dir
                .as_deref()
                .map(Path::new)
                .filter(|p| p.is_absolute())
                .ok_or_else(|| vec![refused("set an absolute `review-dir` outside the project")])?;
            let paths = |p: &Path| {
                p.canonicalize()
                    .map_err(|e| vec![refused(format!("cannot resolve {}: {e}", p.display()))])
            };
            let dir = paths(dir)?;
            if dir.starts_with(paths(&root)?) {
                return Err(vec![refused("keep `review-dir` outside the project")]);
            }
            let mut results = Results::default();
            for (i, entry) in entries.iter().enumerate() {
                let Source::Registry(registry) = &entry.source else {
                    continue;
                };
                let hash = entry
                    .checksum
                    .ok_or_else(|| vec![refused(format!("missing checksum for {}", entry.name))])?;
                let origin = project::registry(&registries, registry);
                let path = dir.join(format!("{}.note", hash.hex().digits(64)));
                match read(&path).and_then(|note| {
                    let evidence = trust.verify(&note, entry, origin, hash)?;
                    let digest = store
                        .keep_review(&note)
                        .map_err(|e| format!("cannot keep the signed review: {e}"))?;
                    Ok([hash, digest, evidence])
                }) {
                    Ok(record) => results.accepted.push(record),
                    Err(reason) => {
                        results.rejected.insert(i, reason);
                    }
                }
            }
            Ok(results)
        })
        .await
}
