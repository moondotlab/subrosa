//! Resolve the three Cargo Vet files together. The files remain the source of the review history.

use super::{
    semver::{Version, VersionReq},
    toml::{self, Document, Node, Table, Value},
};
use crate::vcs::Revision;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const FILES: [&str; 3] = [
    "supply-chain/config.toml",
    "supply-chain/audits.toml",
    "supply-chain/imports.lock",
];
pub(crate) const RUN: u64 = 1;
pub(crate) const DEPLOY: u64 = 3;

/// A closed set of criteria, package policies and evidence. An exemption is never a signed review.
#[derive(Debug, Default)]
pub struct Audits {
    criteria: BTreeMap<String, (u64, u64)>,
    policy: BTreeMap<String, Policy>,
    packages: BTreeMap<String, Package>,
}

#[derive(Debug, Default)]
pub(crate) struct Policy {
    pub(crate) registry: bool,
    pub(crate) criteria: Option<u64>,
    pub(crate) dev: Option<u64>,
    pub(crate) overrides: BTreeMap<String, u64>,
}

type Release = (Version, Option<Revision>);

pub(crate) enum Origin {
    Published,
    Local,
    Git(Revision),
}

#[derive(Debug, Default)]
struct Package {
    reviews: BTreeMap<Release, u64>,
    exemptions: BTreeMap<Release, u64>,
    deltas: BTreeMap<Release, Vec<(Release, u64)>>,
    violations: Vec<(VersionReq, u64)>,
    publishers: Vec<(Version, i64, String)>,
    unpublished: BTreeMap<Version, Version>,
}

fn text<'d>(doc: &'d Document<'d>, row: &Table<'d>, key: &str) -> Result<&'d str, String> {
    doc.string(row, key)
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("expected a string for `{key}`"))
}

fn version(s: &str) -> Result<Version, String> {
    Version::parse(s).map_err(|_| format!("invalid Cargo Vet version `{s}`"))
}

// Only a delta can name a Git revision. A full registry review never proves the contents of a Git tree.
fn endpoint(s: &str) -> Result<Release, String> {
    if let Some((v, id)) = s.split_once("@git:") {
        Ok((
            version(v)?,
            Some(Revision::of_hex(id).ok_or("expected a full Git revision in the Cargo Vet delta")?),
        ))
    } else {
        Ok((version(s)?, None))
    }
}

fn date(doc: &Document<'_>, row: &Table<'_>, key: &str) -> Result<i64, String> {
    let value = text(doc, row, key)?;
    toml::Datetime::parse(value)
        .filter(|dt| dt.time.is_none())
        .and_then(|dt| dt.date)
        .map(|d| d.unix_days())
        .ok_or_else(|| format!("invalid publisher date `{key}`"))
}

fn publisher(doc: &Document<'_>, row: &Table<'_>) -> Result<String, String> {
    match (
        doc.get(row, "user-id").map(|n| &n.value),
        doc.get(row, "trusted-publisher").map(|n| &n.value),
    ) {
        (Some(Value::Integer(id)), None) if *id > 0 => Ok(format!("user:{id}")),
        (None, Some(Value::String(name))) if !name.is_empty() => Ok(format!("publisher:{name}")),
        _ => Err("expected a user-id or trusted-publisher".into()),
    }
}

fn table<'d, 'a>(node: &'d Node<'a>) -> Result<&'d Table<'a>, String> {
    if let Value::Table(t) = &node.value {
        Ok(t)
    } else {
        Err("expected a Cargo Vet table".into())
    }
}

fn keys(doc: &Document<'_>, row: &Table<'_>, allowed: &[&str]) -> Result<(), String> {
    for (key, _) in doc.entries(row) {
        if !allowed.contains(&key.name.as_ref()) {
            return Err(format!("unsupported Cargo Vet key `{}`", key.name));
        }
    }
    Ok(())
}

fn entries<'d, 'a>(
    doc: &'d Document<'a>,
    parent: &Table<'a>,
    name: &str,
) -> Result<impl Iterator<Item = (&'d str, &'d Node<'a>)>, String> {
    let section = doc.table(parent, name).map_err(|e| e.to_string())?;
    Ok(section
        .into_iter()
        .flat_map(move |t| doc.entries(t).map(|(k, v)| (k.name.as_ref(), v))))
}

fn rows(
    doc: &Document<'_>,
    root: &Table<'_>,
    section: &str,
    mut read: impl FnMut(&str, &Table<'_>) -> Result<(), String>,
) -> Result<(), String> {
    for (name, node) in entries(doc, root, section)? {
        let Value::Array(list) = &node.value else {
            return Err(format!("expected an array for `{section}.{name}`"));
        };
        for row in doc.items(list) {
            read(name, table(row)?).map_err(|why| format!("`{section}.{name}`: {why}"))?;
        }
    }
    Ok(())
}

impl Audits {
    fn mask(&self, doc: &Document<'_>, node: &Node<'_>, direct: bool) -> Result<u64, String> {
        let one = |node: &Node<'_>| {
            let Value::String(name) = &node.value else {
                return Err("expected a criterion name".to_owned());
            };
            self.criteria
                .get(name.as_ref())
                .map(|&(bit, closure)| if direct { bit } else { closure })
                .ok_or_else(|| format!("unknown Cargo Vet criterion `{name}`"))
        };
        match &node.value {
            Value::Array(list) => doc.items(list).try_fold(0, |mask, item| Ok(mask | one(item)?)),
            _ => one(node),
        }
    }

    fn required(&self, doc: &Document<'_>, row: &Table<'_>) -> Result<u64, String> {
        let mask = self.mask(
            doc,
            doc.get(row, "criteria").ok_or("missing criteria")?,
            doc.get(row, "violation").is_some(),
        )?;
        if mask == 0 {
            return Err("an audit needs at least one criterion".into());
        }
        Ok(mask)
    }

    fn definitions(&mut self, doc: &Document<'_>) -> Result<(), String> {
        self.criteria.insert("safe-to-run".into(), (RUN, RUN));
        self.criteria.insert("safe-to-deploy".into(), (2, DEPLOY));
        let mut defs = Vec::new();
        for (name, node) in entries(doc, doc.root(), "criteria")? {
            if self.criteria.len() == 64 || self.criteria.contains_key(name) {
                return Err(format!("duplicate or excess Cargo Vet criterion `{name}`"));
            }
            let row = table(node)?;
            keys(
                doc,
                row,
                &["description", "description-url", "implies", "aggregated-from"],
            )?;
            let bit = 1u64 << self.criteria.len();
            self.criteria.insert(name.to_owned(), (bit, bit));
            if let Some(implies) = doc.get(row, "implies") {
                defs.push((name, bit, implies));
            }
        }
        // Each step extends every path through one more criterion, including a cycle.
        for (name, bit, node) in defs {
            let implies = self.mask(doc, node, false)?;
            if implies & bit != 0 {
                return Err(format!("cyclic implication for `{name}`"));
            }
            for (_, value) in self.criteria.values_mut().filter(|(_, mask)| *mask & bit != 0) {
                *value |= implies;
            }
        }
        Ok(())
    }

    fn policies(&mut self, doc: &Document<'_>) -> Result<(), String> {
        for (name, node) in entries(doc, doc.root(), "policy")? {
            let row = table(node)?;
            keys(
                doc,
                row,
                &[
                    "audit-as-crates-io",
                    "criteria",
                    "dev-criteria",
                    "dependency-criteria",
                    "notes",
                ],
            )?;
            let get = |field| doc.get(row, field).map(|n| self.mask(doc, n, false)).transpose();
            let registry = match doc.get(row, "audit-as-crates-io").map(|n| &n.value) {
                None => false,
                Some(Value::Boolean(value)) => *value,
                _ => return Err("expected a boolean for audit-as-crates-io".into()),
            };
            let mut overrides = BTreeMap::new();
            for (dep, criteria) in entries(doc, row, "dependency-criteria")? {
                overrides.insert(dep.to_owned(), self.mask(doc, criteria, false)?);
            }
            self.policy.insert(
                name.into(),
                Policy {
                    registry,
                    criteria: get("criteria")?,
                    dev: get("dev-criteria")?,
                    overrides,
                },
            );
        }
        rows(doc, doc.root(), "exemptions", |name, row| {
            keys(doc, row, &["version", "criteria", "suggest", "notes"])?;
            let mask = self.required(doc, row)?;
            let v = version(text(doc, row, "version")?)?;
            *self
                .packages
                .entry(name.into())
                .or_default()
                .exemptions
                .entry((v, None))
                .or_default() |= mask;
            Ok(())
        })
    }

    fn locked(&mut self, doc: &Document<'_>) -> Result<(), String> {
        rows(doc, doc.root(), "publisher", |name, row| {
            keys(
                doc,
                row,
                &[
                    "version",
                    "when",
                    "user-id",
                    "user-login",
                    "user-name",
                    "trusted-publisher",
                ],
            )?;
            self.packages.entry(name.into()).or_default().publishers.push((
                version(text(doc, row, "version")?)?,
                date(doc, row, "when")?,
                publisher(doc, row)?,
            ));
            Ok(())
        })?;
        rows(doc, doc.root(), "unpublished", |name, row| {
            keys(doc, row, &["version", "audited_as"])?;
            let v = version(text(doc, row, "version")?)?;
            let as_version = version(text(doc, row, "audited_as")?)?;
            if self
                .packages
                .entry(name.into())
                .or_default()
                .unpublished
                .insert(v, as_version)
                .is_some()
            {
                return Err("duplicate unpublished version".into());
            }
            Ok(())
        })
    }

    fn evidence(&mut self, doc: &Document<'_>, root: &Table<'_>, local: bool) -> Result<(), String> {
        keys(
            doc,
            root,
            if local {
                &["criteria", "audits", "wildcard-audits", "trusted"]
            } else {
                &["audits", "wildcard-audits"]
            },
        )?;
        rows(doc, root, "audits", |name, row| {
            keys(
                doc,
                row,
                &[
                    "who",
                    "criteria",
                    "version",
                    "delta",
                    "violation",
                    "notes",
                    "aggregated-from",
                    "importable",
                ],
            )?;
            let mask = self.required(doc, row)?;
            let package = self.packages.entry(name.to_owned()).or_default();
            let field = |k| doc.string(row, k).map_err(|e| e.to_string());
            match (field("version")?, field("delta")?, field("violation")?) {
                (Some(s), None, None) => *package.reviews.entry((version(s)?, None)).or_default() |= mask,
                (None, Some(s), None) => {
                    let (from, to) = s.split_once(" -> ").ok_or("expected a directed version delta")?;
                    package
                        .deltas
                        .entry(endpoint(from)?)
                        .or_default()
                        .push((endpoint(to)?, mask));
                }
                (None, None, Some(s)) => {
                    let req = VersionReq::parse(s).map_err(|_| "invalid violation range")?;
                    package.violations.push((req, mask));
                }
                _ => return Err("specify exactly one version, delta or violation".into()),
            }
            Ok(())
        })?;
        for section in ["wildcard-audits", "trusted"] {
            rows(doc, root, section, |name, row| {
                keys(
                    doc,
                    row,
                    &[
                        "who",
                        "criteria",
                        "user-id",
                        "trusted-publisher",
                        "start",
                        "end",
                        "renew",
                        "notes",
                        "aggregated-from",
                    ],
                )?;
                let mask = self.required(doc, row)?;
                let id = publisher(doc, row)?;
                let span = date(doc, row, "start")?..date(doc, row, "end")?;
                if span.is_empty() {
                    return Err("invalid publisher date range".into());
                }
                let package = self.packages.entry(name.into()).or_default();
                for (v, when, owner) in &package.publishers {
                    if owner == &id && span.contains(when) {
                        *package.reviews.entry((v.clone(), None)).or_default() |= mask;
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

impl Package {
    // Each edge can transfer each criterion once. An uncovered delta cycle cannot create an audit.
    fn extend(&self, covered: &mut BTreeMap<Release, u64>) {
        let mut queue: BTreeSet<_> = covered.keys().cloned().collect();
        while let Some(from) = queue.pop_first() {
            let available = covered.get(&from).copied().unwrap_or_default();
            for (to, mask) in self.deltas.get(&from).into_iter().flatten() {
                let held = covered.entry(to.clone()).or_default();
                let extra = available & mask & !*held;
                if extra != 0 {
                    *held |= extra;
                    queue.insert(to.clone());
                }
            }
        }
    }

    fn finish(&mut self, name: &str) -> Result<(), String> {
        let checks = self.reviews.len() + self.exemptions.len() + self.deltas.values().map(Vec::len).sum::<usize>();
        if checks.saturating_mul(self.violations.len()) > 1_000_000 {
            return Err(format!("too many Cargo Vet violation checks for `{name}`"));
        }
        for (req, denied) in &self.violations {
            let conflicts = |v: &Release, mask: &u64| mask & denied != 0 && req.matches(&v.0);
            if self
                .reviews
                .iter()
                .chain(&self.exemptions)
                .any(|(v, c)| conflicts(v, c))
                || self
                    .deltas
                    .iter()
                    .any(|(from, edges)| edges.iter().any(|(to, c)| conflicts(from, c) || conflicts(to, c)))
            {
                return Err(format!(
                    "a Cargo Vet violation conflicts with a review or exemption for `{name}`"
                ));
            }
        }
        let mut reviewed = std::mem::take(&mut self.reviews);
        let mut exempt = std::mem::take(&mut self.exemptions);
        self.extend(&mut reviewed);
        self.extend(&mut exempt);
        self.reviews = reviewed;
        self.exemptions = exempt;
        Ok(())
    }
}

impl Audits {
    /// Load the original config, audit history and locked imports without fetching or rewriting them.
    ///
    /// # Errors
    ///
    /// Reports incomplete imports, contradictory claims and rules that cannot be enforced.
    pub fn parse(files: [&[u8]; 3]) -> Result<Self, String> {
        let read = |i: usize| toml::parse(files[i]).map_err(|_| format!("invalid Cargo Vet file `{}`", FILES[i]));
        let config = read(0)?;
        let local = read(1)?;
        let lock = read(2)?;
        keys(
            &config,
            config.root(),
            &["cargo-vet", "imports", "policy", "exemptions", "default-criteria"],
        )?;
        keys(&lock, lock.root(), &["audits", "publisher", "unpublished"])?;
        if let Some(node) = config.get(config.root(), "cargo-vet") {
            let row = table(node)?;
            keys(&config, row, &["version"])?;
            if text(&config, row, "version")? != "0.10" {
                return Err("expected Cargo Vet config version 0.10".into());
            }
        }
        let mut audits = Self::default();
        audits.definitions(&local)?;
        audits.policies(&config)?;
        audits.locked(&lock)?;
        audits.evidence(&local, local.root(), true)?;
        let mut imports = BTreeMap::new();
        for (name, node) in entries(&config, config.root(), "imports")? {
            let row = table(node)?;
            keys(&config, row, &["url", "criteria-map", "exclude", "notes"])?;
            if config.get(row, "url").is_none() {
                return Err(format!("missing Cargo Vet import URL for `{name}`"));
            }
            imports.insert(name, row);
        }
        // Cargo Vet has already translated imported criteria in imports.lock.
        for (name, node) in entries(&lock, lock.root(), "audits")? {
            let Some(source) = imports.remove(name) else {
                return Err(format!("unconfigured Cargo Vet import `{name}`"));
            };
            let imported = table(node)?;
            if let Some(list) = config.array(source, "exclude").map_err(|e| e.to_string())? {
                for item in config.items(list) {
                    let Value::String(package) = &item.value else {
                        return Err(format!("expected a package name in `imports.{name}.exclude`"));
                    };
                    for section in ["audits", "wildcard-audits"] {
                        if lock
                            .table(imported, section)
                            .map_err(|e| e.to_string())?
                            .is_some_and(|t| lock.get(t, package).is_some())
                        {
                            return Err(format!(
                                "Cargo Vet import `{name}` still includes excluded package `{package}`"
                            ));
                        }
                    }
                }
            }
            audits.evidence(&lock, imported, false)?;
        }
        if let Some(name) = imports.keys().next() {
            return Err(format!("missing locked Cargo Vet import `{name}`"));
        }
        for (name, package) in &mut audits.packages {
            package.finish(name)?;
        }
        Ok(audits)
    }

    pub(crate) fn policy(&self, name: &str, v: &Version) -> Option<&Policy> {
        self.policy
            .get(&format!("{name}:{v}"))
            .or_else(|| self.policy.get(name))
    }

    // Keep local unpublished aliases out of the registry graph. Never give them authority over registry packages.
    pub(crate) fn check(&self, name: &str, v: &Version, origin: Origin, required: u64) -> Result<bool, String> {
        let package = self.packages.get(name);
        let mut release = (
            v.clone(),
            match origin {
                Origin::Git(id) => Some(id),
                _ => None,
            },
        );
        let mut reviewed = 0;
        let mut exempt = 0;
        if let Some(p) = package {
            for depth in 0..=p.unpublished.len() {
                reviewed |= p.reviews.get(&release).copied().unwrap_or_default();
                exempt |= p.exemptions.get(&release).copied().unwrap_or_default();
                if !matches!(origin, Origin::Local) {
                    break;
                }
                let Some(next) = p.unpublished.get(&release.0) else {
                    break;
                };
                if depth == p.unpublished.len() {
                    return Err("cyclic unpublished version mapping".into());
                }
                release.0.clone_from(next);
            }
        }
        let missing = required & !(reviewed | exempt);
        if missing == 0 {
            return Ok(required & !reviewed != 0);
        }
        let names = self
            .criteria
            .iter()
            .filter(|(_, (bit, _))| missing & bit != 0)
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        Err(format!(
            "missing Cargo Vet coverage for `{name} {v}` under {}",
            names.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Audits, DEPLOY, Origin, RUN, Version};

    /// A publisher grant stops before its end date. A local version alias cannot cover a registry archive.
    #[test]
    fn publisher_identity_time_and_origin_limit_coverage() {
        let policy = b"[policy.util]\naudit-as-crates-io=true\n";
        let history =
            b"[[wildcard-audits.util]]\ncriteria='safe-to-deploy'\nuser-id=9\nstart='2025-01-01'\nend='2026-01-01'\n";
        let locked = b"[[publisher.util]]\nversion='1.0.0'\nwhen='2025-01-01'\nuser-id=9\n\
                       [[publisher.util]]\nversion='1.0.1'\nwhen='2025-03-01'\nuser-id=8\n\
                       [[publisher.util]]\nversion='1.0.2'\nwhen='2026-01-01'\nuser-id=9\n\
                       [[unpublished.util]]\nversion='1.0.3'\naudited_as='1.0.0'\n";
        let set = Audits::parse([policy, history, locked]).unwrap();
        let result = |patch, local, mask| {
            set.check(
                "util",
                &Version::new(1, 0, patch),
                if local { Origin::Local } else { Origin::Published },
                mask,
            )
        };
        assert_eq!(result(0, false, DEPLOY), Ok(false));
        for patch in [1, 2, 3] {
            assert_eq!(
                result(patch, false, RUN),
                Err(format!(
                    "missing Cargo Vet coverage for `util 1.0.{patch}` under safe-to-run"
                ))
            );
        }
        assert_eq!(result(3, true, RUN), Ok(false));
    }

    /// Only a delta to the locked Git revision can extend a registry review to a changed tree.
    #[test]
    fn a_git_delta_covers_only_the_named_commit() {
        let commit = "a".repeat(40);
        let audits = format!(
            "[[audits.dep]]\nversion='1.0.0'\ncriteria='safe-to-run'\n[[audits.dep]]\ndelta='1.0.0 -> 1.0.0@git:{commit}'\ncriteria='safe-to-run'\n"
        );
        let set = Audits::parse([b"", audits.as_bytes(), b""]).unwrap();
        let check = |id: &str| {
            set.check(
                "dep",
                &Version::new(1, 0, 0),
                Origin::Git(crate::vcs::Revision::of_hex(id).unwrap()),
                RUN,
            )
        };
        assert_eq!(check(&commit), Ok(false));
        assert_eq!(
            check(&"b".repeat(40)),
            Err("missing Cargo Vet coverage for `dep 1.0.0` under safe-to-run".into())
        );
    }
}
