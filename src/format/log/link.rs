//! A signed final artifact, its object inventory and optional compiler call graph.

use super::{Broken, NOTE_LIMIT, review::decoded, sha256};
use crate::{
    digest::{B3, Sha256},
    format::{semver::Version, team::namespace_name},
};
use std::collections::BTreeMap;

pub(crate) const LIMIT: usize = 32 << 20;
pub(crate) const ROWS: usize = 65_536;

fn fields<const N: usize>(line: &str) -> Result<[&str; N], Broken> {
    let invalid = Broken("expected single spaces and the exact release fields");
    let mut fields = line.split(' ');
    let mut row = [""; N];
    for value in &mut row {
        *value = fields.next().filter(|s| !s.is_empty()).ok_or(invalid)?;
    }
    if fields.next().is_some() {
        return Err(invalid);
    }
    Ok(row)
}

fn lines(text: &str) -> Result<impl Iterator<Item = &str>, Broken> {
    if text.len() > LIMIT || !text.is_ascii() {
        return Err(Broken("expected ASCII release evidence up to 32 MiB"));
    }
    Ok(text
        .strip_suffix('\n')
        .ok_or(Broken("missing final LF in release evidence"))?
        .split('\n'))
}

fn digest(text: &str) -> Result<Sha256, Broken> {
    sha256(text).ok_or(Broken("expected a 64-digit lowercase SHA-256 digest"))
}

fn target(triple: &str) -> Result<&str, Broken> {
    if triple.len() > 128 || !triple.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) {
        return Err(Broken("invalid release target"));
    }
    Ok(triple)
}

fn decode(field: &str, limit: usize) -> Result<String, Broken> {
    decoded(field, limit)
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or(Broken("invalid base64 or decoded release field"))
}

/// The publisher binds the final bytes of one executable to a specific target and toolchain.
#[derive(Debug)]
pub struct Link<'a> {
    pub(crate) publisher: &'a str,
    pub(crate) artifact: Sha256,
    pub(crate) target: &'a str,
    pub(crate) toolchain: Sha256,
    pub(crate) map: Sha256,
    pub(crate) inventory: Sha256,
    pub(crate) calls: Option<Sha256>,
}

impl<'a> Link<'a> {
    /// Read the body before signing or after checking the publisher signature.
    ///
    /// # Errors
    ///
    /// Refuse an ambiguous publisher, target or digest.
    pub fn parse(body: &'a str) -> Result<Self, Broken> {
        let invalid = Broken("invalid subrosa-link-v1 header");
        if body.len() > NOTE_LIMIT {
            return Err(invalid);
        }
        let mut rows = lines(body)?;
        let [tag, publisher, artifact, triple, toolchain, map, inventory, calls] = fields(rows.next().ok_or(invalid)?)?;
        if tag != "subrosa-link-v1" || rows.next().is_some() || !namespace_name(publisher) {
            return Err(invalid);
        }
        Ok(Self {
            publisher,
            artifact: digest(artifact)?,
            target: target(triple)?,
            toolchain: digest(toolchain)?,
            map: digest(map)?,
            inventory: digest(inventory)?,
            calls: (calls != "-").then(|| digest(calls)).transpose()?,
        })
    }
}

/// One contribution to the final link. A missing value leaves that contribution unverified.
#[derive(Debug)]
pub struct Input<'a> {
    pub(crate) id: Sha256,
    pub(crate) kind: &'a str,
    pub(crate) object: Sha256,
    pub(crate) origin: String,
    pub(crate) package: &'a str,
    pub(crate) version: Version,
    pub(crate) archive: Sha256,
    pub(crate) license: String,
}

/// Parse each inventory row once, in ascending order of the link map entry digest.
///
/// # Errors
///
/// Reject duplicate inputs, unknown kinds, invalid fields or more than 65536 inputs.
pub fn inventory(text: &str) -> Result<BTreeMap<Sha256, Option<Input<'_>>>, Broken> {
    let mut inputs = BTreeMap::new();
    for row in lines(text)? {
        let [id, kind, object, origin, name, version, archive, license] = fields(row)?;
        let id = digest(id)?;
        if inputs.len() == ROWS || inputs.last_key_value().is_some_and(|(last, _)| *last >= id) {
            return Err(Broken("expected up to 65536 distinct sorted link inputs"));
        }
        if !matches!(kind, "rust" | "native" | "system" | "unknown") {
            return Err(Broken("invalid link input kind"));
        }
        if name != "-" && !crate::project::is_crate_name(name, false) {
            return Err(Broken("invalid link package name"));
        }
        let version = if version == "-" {
            None
        } else {
            Some(Version::parse(&decode(version, 256)?).map_err(|_| Broken("invalid link package version"))?)
        };
        let object = (object != "-").then(|| digest(object)).transpose()?;
        let origin = (origin != "-").then(|| decode(origin, 2048)).transpose()?;
        let archive = (archive != "-").then(|| digest(archive)).transpose()?;
        let license = (license != "-").then(|| decode(license, 4096)).transpose()?;
        let input = match (object, origin, version, archive, license) {
            (Some(object), Some(origin), Some(version), Some(archive), Some(license))
                if kind != "unknown" && name != "-" =>
            {
                Some(Input {
                    id,
                    kind,
                    object,
                    origin,
                    package: name,
                    version,
                    archive,
                    license,
                })
            }
            _ => None,
        };
        inputs.insert(id, input);
    }
    Ok(inputs)
}

pub(crate) type Function = (B3, String);

/// Only compiler-designated entry points and resolved edges can establish reachability.
#[derive(Debug)]
pub struct Calls<'a> {
    pub(crate) artifact: Sha256,
    pub(crate) target: &'a str,
    pub(crate) toolchain: Sha256,
    pub(crate) advisories: Sha256,
    pub(crate) units: Sha256,
    pub(crate) entries: Vec<Function>,
    pub(crate) edges: BTreeMap<Function, Vec<Function>>,
}

fn function(unit: &str, path: &str) -> Result<Function, Broken> {
    if unit.len() != 64 {
        return Err(Broken("invalid compiler unit digest"));
    }
    let bytes = crate::digest::unhex(unit).ok_or(Broken("invalid compiler unit digest"))?;
    Ok((B3::from_bytes(bytes), decode(path, 4096)?))
}

impl<'a> Calls<'a> {
    /// Parse a compiler export. Its five bindings require independent validation against the signed release.
    ///
    /// # Errors
    ///
    /// Reject unknown headers, invalid units, malformed paths and duplicate or unordered edges.
    pub fn parse(text: &'a str) -> Result<Self, Broken> {
        let invalid = Broken("invalid subrosa-calls-v1 header");
        let mut rows = lines(text)?;
        let [tag, artifact, triple, toolchain, advisories, units] = fields(rows.next().ok_or(invalid)?)?;
        if tag != "subrosa-calls-v1" {
            return Err(invalid);
        }
        let mut calls = Self {
            artifact: digest(artifact)?,
            target: target(triple)?,
            toolchain: digest(toolchain)?,
            advisories: digest(advisories)?,
            units: digest(units)?,
            entries: Vec::new(),
            edges: BTreeMap::new(),
        };
        let mut previous = "";
        for (n, row) in rows.enumerate() {
            if n == ROWS || row <= previous {
                return Err(Broken("expected up to 65536 distinct sorted compiler edges"));
            }
            let [from, caller, to, callee] = fields(row)?;
            let destination = function(to, callee)?;
            if (from, caller) == ("-", "-") {
                calls.entries.push(destination);
            } else {
                calls
                    .edges
                    .entry(function(from, caller)?)
                    .or_default()
                    .push(destination);
            }
            previous = row;
        }
        Ok(calls)
    }
}

/// Read Apple's final link map. The input ID covers the entire object line except the line ending.
/// A symbol cannot refer to an absent object. Entry zero represents the linker itself.
///
/// # Errors
///
/// Refuse a truncated map, an unknown input, a gap in the object table or an unsupported architecture.
pub fn apple_map<'a>(map: &'a str, triple: &str) -> Result<BTreeMap<Sha256, &'a str>, Broken> {
    let invalid = Broken("expected a complete Apple link map for the release architecture");
    if map.len() > LIMIT || !map.ends_with('\n') {
        return Err(invalid);
    }
    let mut lines = map.lines();
    let arch = triple.strip_suffix("-apple-darwin").ok_or(invalid)?;
    let cpu = match arch {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => return Err(invalid),
    };
    lines
        .next()
        .and_then(|s| s.strip_prefix("# Path: "))
        .filter(|s| !s.is_empty())
        .ok_or(invalid)?;
    if lines.next().and_then(|s| s.strip_prefix("# Arch: ")) != Some(cpu) || lines.next() != Some("# Object files:") {
        return Err(invalid);
    }
    let index = |text: &str| text.trim().parse::<usize>().ok().filter(|i| *i <= ROWS).ok_or(invalid);
    let mut inputs = BTreeMap::new();
    let mut expected = 0;
    for line in lines.by_ref() {
        if line == "# Sections:" {
            break;
        }
        let (id, path) = line.strip_prefix('[').and_then(|s| s.split_once("] ")).ok_or(invalid)?;
        if index(id)? != expected || path.is_empty() || path.chars().any(char::is_control) {
            return Err(invalid);
        }
        if expected == 0 {
            if path != "linker synthesized" {
                return Err(invalid);
            }
        } else if inputs.insert(Sha256::of(line.as_bytes()), path).is_some() {
            return Err(invalid);
        }
        expected += 1;
    }
    if inputs.is_empty() || !lines.by_ref().any(|line| line == "# Symbols:") {
        return Err(invalid);
    }
    let mut linked = false;
    for row in lines.take_while(|s| *s != "# Dead Stripped Symbols:") {
        if row.starts_with("# Address") {
            continue;
        }
        let (_, suffix) = row.split_once('[').ok_or(invalid)?;
        let (id, name) = suffix.split_once(']').ok_or(invalid)?;
        let id = index(id)?;
        if id >= expected || name.trim().is_empty() {
            return Err(invalid);
        }
        linked |= id != 0;
    }
    if !linked {
        return Err(invalid);
    }
    Ok(inputs)
}

pub(crate) struct Bound<'a> {
    pub(crate) objects: Vec<(&'a str, Input<'a>)>,
    pub(crate) calls: Option<Calls<'a>>,
}

impl Link<'_> {
    // Match the sorted input IDs once. The signer also checks each object at its map path.
    pub(crate) fn bind<'a>(
        &self,
        artifact: Sha256,
        map: &'a str,
        items: &'a str,
        export: Option<&'a str>,
    ) -> Result<Bound<'a>, Broken> {
        if artifact != self.artifact
            || Sha256::of(map.as_bytes()) != self.map
            || Sha256::of(items.as_bytes()) != self.inventory
            || export.map(|s| Sha256::of(s.as_bytes())) != self.calls
        {
            return Err(Broken(
                "the binary or detached release evidence differs from the receipt",
            ));
        }
        let paths = apple_map(map, self.target)?;
        let inputs = inventory(items)?;
        let mismatch = Broken("the inventory must identify each link map input exactly once");
        if paths.len() != inputs.len() {
            return Err(mismatch);
        }
        let mut objects = Vec::with_capacity(paths.len());
        for ((id, path), (key, input)) in paths.into_iter().zip(inputs) {
            if key != id {
                return Err(mismatch);
            }
            let input = input.ok_or(Broken("a link input lacks a known object, package, source or license"))?;
            objects.push((path, input));
        }
        let calls = export.map(Calls::parse).transpose()?;
        if calls
            .as_ref()
            .is_some_and(|c| (c.target, c.artifact, c.toolchain) != (self.target, self.artifact, self.toolchain))
        {
            return Err(Broken("the compiler export belongs to a different release"));
        }
        Ok(Bound { objects, calls })
    }
}
