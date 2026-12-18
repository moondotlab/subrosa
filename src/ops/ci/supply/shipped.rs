//! Verify the final artifact in a release job. Ordinary builds never read a link map.

pub(crate) mod retained;

use super::{Answer, Check, Findings, Report, Request, Session, Usage, report};
use crate::{
    diagnostic::Diagnostic,
    digest::Sha256,
    format::log::{
        Key, NOTE_LIMIT,
        link::{self, Link},
    },
    project::{self, config::Machine, supply::Supply},
    store::{self, Store},
    sys::rt,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::Instant,
};

fn incomplete(why: impl Into<String>) -> Diagnostic {
    Diagnostic::error("SR6024", why.into())
        .help("restore the signed receipt, map and inventory for this executable. Check `link-trust` on the machine")
}

fn read(path: &Path, bound: usize) -> Result<String, Diagnostic> {
    store::read_note(path, bound, || {
        io::Error::other("expected a regular release file within its size limit")
    })
    .map_err(|e| incomplete(format!("cannot read {}: {e}", path.display())))
}

struct Trust {
    key: Key,
    target: String,
    toolchain: Sha256,
}

impl Trust {
    fn parse(text: &str) -> Result<Self, Diagnostic> {
        let mut fields = text.split_ascii_whitespace();
        let invalid =
            || incomplete("set a release verifier, target triple and toolchain SHA-256 digest in `link-trust`");
        let key = Key::parse(fields.next().ok_or_else(invalid)?).map_err(|_| invalid())?;
        let target = fields.next().ok_or_else(invalid)?.to_owned();
        let toolchain = fields.next().and_then(crate::format::log::sha256).ok_or_else(invalid)?;
        if fields.next().is_some() {
            return Err(invalid());
        }
        Ok(Self { key, target, toolchain })
    }

    fn open<'a>(&self, note: &'a str, target: &str) -> Result<Link<'a>, Diagnostic> {
        if !Key::single(note) {
            return Err(incomplete("expected exactly one release signature"));
        }
        let body = self
            .key
            .open(note)
            .map_err(|_| incomplete("the release signature does not match the trusted key"))?;
        let link = Link::parse(body).map_err(|e| incomplete(e.0))?;
        if link.publisher != self.key.name() || link.target != target || link.toolchain != self.toolchain {
            return Err(incomplete(
                "the release publisher, target or toolchain differs from machine policy",
            ));
        }
        Ok(link)
    }
}

struct Evidence {
    artifact: Sha256,
    map: Vec<u8>,
    inventory: String,
    calls: Option<String>,
}

// A universal file has one digest. Each slice must have its own signed map and inventory.
fn image(binary: &Path, target: &str) -> Result<(Sha256, Option<&'static str>), Diagnostic> {
    let problem = |e: io::Error| incomplete(format!("cannot verify {}: {e}", binary.display()));
    let (mut executable, meta) = crate::sys::fs::open_regular(binary)
        .map_err(problem)?
        .filter(|(_, m)| m.len() <= 4_u64 << 30)
        .ok_or_else(|| incomplete("expected a regular executable up to 4 GiB"))?;
    let (first, second) = link::architectures(&mut executable, meta.len()).map_err(|e| incomplete(e.0))?;
    let matches = if first.ends_with("-unknown-linux") {
        matches!(target.strip_prefix(first), Some("-gnu" | "-musl"))
    } else {
        target == first
    };
    let peer = if matches {
        second
    } else if second == Some(target) {
        Some(first)
    } else {
        return Err(incomplete("the executable architecture differs from machine policy"));
    };
    Ok((object_hash(&mut executable, 0..meta.len()).map_err(problem)?, peer))
}

impl Evidence {
    fn read(artifact: Sha256, file: &Path, calls: bool) -> Result<Self, Diagnostic> {
        let path = file.with_added_extension("map");
        let map = store::read_document(&path, link::MAP_LIMIT, || {
            io::Error::other("expected a bounded release map")
        })
        .map_err(|e| incomplete(format!("cannot read {}: {e}", path.display())))?;
        let inventory = read(&file.with_added_extension("inventory"), link::LIMIT)?;
        let calls = calls
            .then(|| read(&file.with_added_extension("calls"), link::LIMIT))
            .transpose()?;
        Ok(Self {
            artifact,
            map,
            inventory,
            calls,
        })
    }

    fn bind(&self, link: &Link<'_>) -> Result<link::Bound<'_>, Diagnostic> {
        link.bind(self.artifact, &self.map, &self.inventory, self.calls.as_deref())
            .map_err(|e| incomplete(e.0))
    }
}

pub(crate) async fn audit(
    runtime: &rt::Context,
    request: &Request<'_>,
    binary: &Path,
    receipt: &Path,
    refresh: bool,
) -> Answer<Report> {
    Session::found(runtime, request, async |session, root| {
        let start = Instant::now();
        let config = session.engine.get::<Machine>(runtime, &"link-trust".to_owned()).await?;
        let trust = Trust::parse(config.as_deref().unwrap_or_default()).map_err(|e| vec![e])?;
        let path = receipt.to_owned();
        let binary = binary.to_owned();
        let target = trust.target.clone();
        let (artifact, peer) = runtime
            .blocking(0, move || image(&binary, &target))
            .await
            .map_err(|e| vec![e])?;
        let mut notes = Vec::new();
        for target in std::iter::once(trust.target.as_str()).chain(peer) {
            let file = if target == trust.target {
                path.clone()
            } else {
                path.with_added_extension(target)
            };
            let (file, note) = runtime
                .blocking(NOTE_LIMIT, move || read(&file, NOTE_LIMIT).map(|s| (file, s)))
                .await
                .map_err(|e| vec![e])?;
            notes.push((target, file, note));
        }
        let mut proofs = Vec::new();
        let mut pieces = Vec::new();
        for (target, file, note) in &notes {
            let link = trust.open(note, target).map_err(|e| vec![e])?;
            let file = file.clone();
            let calls = link.calls.is_some();
            let evidence = runtime
                .blocking(link::MAP_LIMIT, move || Evidence::read(artifact, &file, calls))
                .await
                .map_err(|e| vec![e])?;
            pieces.push((link, evidence));
        }
        for (link, evidence) in &pieces {
            proofs.push((link.target, evidence.bind(link).map_err(|e| vec![e])?));
        }
        let functions = proofs.iter().any(|(_, bound)| bound.calls.is_some());
        let (project, _) = project::load_in(runtime, &mut session.engine, root).await?;
        let default = Supply::default();
        let policy = project.settings.supply.as_deref().unwrap_or(&default);
        let store = Store::new(session.store("release audit")?);
        let snapshot = session
            .snapshot(runtime, root, &store, Some(policy), refresh, functions)
            .await
            .map_err(|e| vec![e])?;
        let resolved = super::resolve_expiries(policy, &snapshot).map_err(|e| vec![e])?;
        let policy = resolved.as_ref();
        let mut packages = BTreeSet::new();
        let mut findings = Findings::new();
        let usage = Usage::default();
        let now = crate::resolve::instant();
        let mut errors = Vec::new();
        let mut inputs = 0;
        for (target, bound) in &proofs {
            let mut checked = BTreeSet::new();
            inputs += bound.objects.len();
            let calls = match &bound.calls {
                Some(calls) => compiler(session, runtime, request, root, calls, &snapshot).await,
                None => Ok(Reached::new()),
            };
            for (_, input) in &bound.objects {
                let (name, version, origin) = (input.package, &input.version, input.origin.as_str());
                let package = (input.kind, origin, name, version, input.archive);
                packages.insert(package);
                let first = checked.insert((package, None));
                // A single package can contribute objects under different licenses.
                if !checked.insert((package, Some(&input.license))) {
                    continue;
                }
                let id = input.id;
                let mut check = Check {
                    member: false,
                    registry: input.kind == "rust",
                    source_git: false,
                    direct: true,
                    transitive: true,
                    policy,
                    name,
                    version: Some(version),
                    parents: &BTreeSet::new(),
                    now,
                    findings: &mut findings,
                    used: &usage,
                    context: &|| format!("{} input {id} of {artifact} for {target}", input.kind),
                };
                check.expression(Some(&input.license), input.kind == "rust");
                if first && input.kind == "rust" {
                    let arch = target.split_once('-').map(|(arch, _)| arch);
                    let paths = calls
                        .as_ref()
                        .ok()
                        .filter(|map| !map.is_empty())
                        .and_then(|map| map.get(&(name.to_owned(), version.to_string(), origin.to_owned())));
                    let os = if target.ends_with("-apple-darwin") {
                        "macos"
                    } else if target.ends_with("-windows-msvc") {
                        "windows"
                    } else {
                        "linux"
                    };
                    check.advisories(&snapshot, (Some(os), arch), origin, paths, false);
                }
            }
            if let Err(issues) = calls {
                errors.extend(issues)
            }
        }
        let mut result = report(
            Some(policy),
            "link receipt",
            &snapshot,
            packages.len(),
            findings,
            start.elapsed(),
        );
        if !errors.is_empty() {
            result.findings.extend(errors);
            result.deny_exit |= 2;
        }
        result.release = Some((artifact, inputs));
        Ok(result)
    })
    .await
}

const SEED: &str = "SUBROSA_LINK_SIGNING_KEY";

pub(crate) fn verifier(name: &str) -> Result<String, Diagnostic> {
    store::team::verifier(SEED, name)
        .map(|key| key.to_string())
        .map_err(|e| incomplete(e.to_string()))
}

fn object_hash(file: &mut std::fs::File, range: std::ops::Range<u64>) -> io::Result<Sha256> {
    use std::io::{Seek as _, SeekFrom};
    file.seek(SeekFrom::Start(range.start))?;
    let mut reader = file.take(range.end - range.start);
    let mut hash = crate::digest::Sha256Stream::default();
    crate::digest::absorb(&mut reader, |data| {
        hash.update(data);
        Ok(())
    })?;
    if reader.limit() != 0 {
        return Err(io::Error::other("truncated link input"));
    }
    Ok(hash.digest())
}

// Apple names an archive once per member. Open and scan each archive just once.
fn visit_objects<'a>(
    objects: impl Iterator<Item = (&'a str, Sha256)>,
    mut resolve: impl FnMut(&str) -> Result<PathBuf, Diagnostic>,
    mut visit: impl FnMut(Sha256, Sha256, &str, &str) -> Result<(), Diagnostic>,
) -> Result<(), Diagnostic> {
    let mut files = BTreeMap::<_, BTreeMap<_, _>>::new();
    for (spelling, expected) in objects {
        let (file, member) = spelling
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once('('))
            .map_or((spelling, None), |(archive, name)| (archive, Some(name.as_bytes())));
        if files.entry(file).or_default().insert(member, expected).is_some() {
            return Err(incomplete(format!("ambiguous input `{spelling}`")));
        }
    }
    for (path, mut expected) in files {
        let problem = |e: io::Error| incomplete(format!("cannot verify `{path}`: {e}"));
        let resolved = resolve(path)?;
        let (mut file, meta) = crate::sys::fs::open_regular(&resolved)
            .map_err(problem)?
            .filter(|(_, m)| m.len() <= 256 << 20)
            .ok_or_else(|| incomplete(format!("expected a regular input up to 256 MiB at `{path}`")))?;
        if let Some(hash) = expected.remove(&None) {
            visit(
                hash,
                object_hash(&mut file, 0..meta.len()).map_err(problem)?,
                "object",
                path,
            )?;
        }
        if expected.is_empty() {
            continue;
        }
        let (members, _) = crate::format::archive::members(&mut file).map_err(problem)?;
        let mut seen = BTreeSet::new();
        for member in &members {
            let name = member.name.as_slice();
            if !seen.insert(name) {
                return Err(incomplete(format!("duplicate archive member in `{path}`")));
            }
            if let Some(hash) = expected.remove(&Some(name)) {
                let range = member.body.start as u64..member.body.end as u64;
                visit(
                    hash,
                    object_hash(&mut file, range).map_err(problem)?,
                    "archive member in",
                    path,
                )?;
            }
        }
        if !expected.is_empty() {
            return Err(incomplete(format!("missing archive member in `{path}`")));
        }
    }
    Ok(())
}

pub(crate) async fn sign(
    runtime: &rt::Context,
    request: &Request<'_>,
    binary: &Path,
    path: &Path,
) -> Result<usize, Vec<Diagnostic>> {
    let machine = super::super::super::query::machine_of(runtime, request).await?;
    let settings = project::config::value(&machine.settings, "link-trust").unwrap_or_default();
    let trust = Trust::parse(settings).map_err(|e| vec![e])?;
    let path = path.to_owned();
    let binary = binary.to_owned();
    runtime
        .blocking(link::MAP_LIMIT, move || {
            publish(&trust, &binary, &path, |name| {
                // The linker follows aliases such as an SDK's libSystem.tbd. Verify the opened target by digest.
                crate::sys::fs::real(Path::new(name)).map_err(|e| incomplete(format!("cannot verify `{name}`: {e}")))
            })
        })
        .await
        .map_err(|e| vec![e])
}

fn publish(
    trust: &Trust,
    binary: &Path,
    path: &Path,
    resolve: impl Fn(&str) -> Result<PathBuf, Diagnostic>,
) -> Result<usize, Diagnostic> {
    let export = path
        .with_added_extension("calls")
        .try_exists()
        .map_err(|e| incomplete(e.to_string()))?;
    let (artifact, _) = image(binary, &trust.target)?;
    let evidence = Evidence::read(artifact, path, export)?;
    let digest = |text: &str| Sha256::of(text.as_bytes()).hex().digits(64).to_owned();
    let functions = evidence.calls.as_deref().map_or_else(|| "-".to_owned(), digest);
    let body = format!(
        "subrosa-link-v1 {} {} {} {} {} {} {functions}\n",
        trust.key.name(),
        evidence.artifact.hex().digits(64),
        trust.target,
        trust.toolchain.hex().digits(64),
        Sha256::of(&evidence.map).hex().digits(64),
        digest(&evidence.inventory)
    );
    let link = Link::parse(&body).map_err(|e| incomplete(e.0))?;
    let bound = evidence.bind(&link)?;
    visit_objects(
        bound.objects.iter().map(|(name, input)| (*name, input.object)),
        resolve,
        |expected, actual, kind, name| {
            if expected != actual {
                return Err(incomplete(format!("changed {kind} `{name}`")));
            }
            Ok(())
        },
    )?;
    let secret = store::team::seed(SEED).map_err(|e| incomplete(e.to_string()))?;
    let note = format!("{body}\n{}", trust.key.line(&secret.sign(body.as_bytes()).to_bytes()));
    trust.open(&note, &trust.target)?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| incomplete("expected a receipt file name"))?;
    crate::sys::fs::write_whole(dir, name, note.as_bytes())
        .map_err(|e| incomplete(format!("cannot publish the link receipt: {e}")))?;
    Ok(bound.objects.len())
}

/// Follow resolved calls only. Revisit a destination's classification when a shorter path reaches it.
fn reachable<'a>(
    calls: &'a link::Calls<'_>,
    members: &BTreeMap<crate::digest::B3, bool>,
) -> Result<BTreeMap<&'a link::Function, bool>, Diagnostic> {
    let mut reached = BTreeMap::new();
    let mut pending = Vec::new();
    let unknown = || incomplete("the compiler export names a unit outside this release");
    for entry in &calls.entries {
        if members.get(&entry.0) != Some(&true) {
            return Err(unknown());
        }
        pending.push(entry);
    }
    let mut seen = BTreeSet::new();
    while let Some(from) = pending.pop() {
        if !seen.insert(from) {
            continue;
        }
        let Some(edges) = calls.edges.get(from) else { continue };
        let direct = *members.get(&from.0).ok_or_else(unknown)?;
        for to in edges {
            if !members.contains_key(&to.0) {
                return Err(unknown());
            }
            *reached.entry(to).or_default() |= direct;
            pending.push(to);
        }
    }
    Ok(reached)
}

type Reached<'a> = BTreeMap<super::Package, BTreeMap<&'a str, bool>>;

// The record already binds the features, compiler and exact inputs of each action.
// Hash the five fixed-width digests in unit order. Do not read compiler diagnostics.
async fn compiler<'a>(
    session: &mut Session,
    runtime: &rt::Context,
    request: &Request<'_>,
    root: &project::Root,
    calls: &'a link::Calls<'_>,
    snapshot: &crate::source::advisory::Snapshot,
) -> Result<Reached<'a>, Vec<Diagnostic>> {
    use crate::{digest::Sha256Stream, toolchain::Mode};
    let advisories = snapshot.team.as_ref().map_or(snapshot.hash, |identity| {
        let mut hash = Sha256Stream::default();
        hash.update(snapshot.hash.as_bytes());
        hash.update(identity.as_bytes());
        hash.digest()
    });
    if advisories != calls.advisories {
        return Err(vec![incomplete("the compiler export names a different advisory set")]);
    }
    let plan = crate::plan::Request {
        target: Some(calls.target.to_owned()),
        profile: "release".to_owned(),
        each_kind: true,
        once: true,
        ..Default::default()
    };
    session.lend_resolves(true);
    let planned = session
        .planned(runtime, request, root, (&plan, Mode::Build), None)
        .await?;
    let key = (
        root.clone(),
        plan,
        (Mode::Build, session.store("read compiler evidence")?),
    );
    let records = session.engine.get::<crate::exec::Retained>(runtime, &key).await?;
    session.resolved();
    let records: BTreeMap<_, _> = records.iter().map(|r| (r.unit, r)).collect();
    let mut hash = Sha256Stream::default();
    for record in records.values() {
        let Some(producer) = &record.producer else {
            return Err(vec![incomplete(format!(
                "missing release producer for `{}`",
                record.package
            ))]);
        };
        for field in [
            record.unit,
            producer.toolchain,
            producer.action,
            producer.inputs,
            producer.output,
        ] {
            hash.update(field.as_bytes());
        }
    }
    if hash.digest() != calls.units {
        return Err(vec![incomplete("the compiler export names different build inputs")]);
    }
    let units = &planned.units.units;
    let members = units
        .iter()
        .filter(|u| records.get(&u.id).is_some_and(|r| r.target == calls.target))
        .map(|u| (u.id, u.member()))
        .collect();
    let reached = reachable(calls, &members).map_err(|e| vec![e])?;

    let names = planned.names.read();
    let mut result = Reached::new();
    let positions: BTreeMap<_, _> = units.iter().enumerate().map(|(i, u)| (u.id, i)).collect();
    for ((id, path), direct) in reached {
        let i = positions[id];
        let unit = &units[i];
        let Some(version) = planned.actions.abi[planned.actions.package[i] as usize]
            .version
            .as_deref()
        else {
            continue;
        };
        let source = match unit.place {
            super::Place::Member | super::Place::Path => names.text(unit.dir),
            super::Place::Store { identity, .. } => names.text(identity),
            super::Place::Git { cargo, .. } => names.text(cargo),
        };
        let origin = if source.is_empty() { "." } else { source };
        let key = (
            names.text(unit.package).to_owned(),
            version.to_string(),
            origin.to_owned(),
        );
        *result.entry(key).or_default().entry(path).or_default() |= direct;
    }
    Ok(result)
}
