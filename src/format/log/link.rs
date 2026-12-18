//! A signed final artifact, its object inventory and optional compiler call graph.

use super::{Broken, NOTE_LIMIT, review::decoded, sha256};
use crate::{
    digest::{B3, Sha256},
    format::{semver::Version, team::namespace_name},
};
use std::collections::BTreeMap;

/// A release map includes all symbol lines. LLD can emit more than 32 MiB for a single Windows executable.
pub const MAP_LIMIT: usize = 128 << 20;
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
pub fn apple_map<'a>(map: &'a [u8], triple: &str) -> Result<BTreeMap<Sha256, &'a str>, Broken> {
    let invalid = Broken("expected a complete Apple link map for the release architecture");
    if map.len() > MAP_LIMIT || !map.ends_with(b"\n") {
        return Err(invalid);
    }
    // Apple writes unescaped literal bytes in the symbol column of a Rust link map.
    let mut rows = map[..map.len() - 1].split(|&b| b == b'\n');
    let mut lines = rows.by_ref().map_while(|row| std::str::from_utf8(row).ok()).fuse();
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
    let mut rows = rows.peekable();
    while let Some(row) = rows.next() {
        if row == b"# Dead Stripped Symbols:"
            || row.is_empty() && rows.peek().is_some_and(|&s| s == b"# Dead Stripped Symbols:")
        {
            break;
        }
        if row.starts_with(b"# Address") {
            continue;
        }
        let suffix = row.splitn(2, |&b| b == b'[').nth(1).ok_or(invalid)?;
        let mut fields = suffix.splitn(2, |&b| b == b']');
        let id = index(std::str::from_utf8(fields.next().ok_or(invalid)?).map_err(|_| invalid)?)?;
        if id >= expected || fields.next().is_none_or(|s| s.trim_ascii().is_empty()) {
            return Err(invalid);
        }
        linked |= id != 0;
    }
    if !linked {
        return Err(invalid);
    }
    Ok(inputs)
}

/// Identify the supported architectures without loading an executable into memory.
/// The ELF machine field identifies the CPU. The signed target must supply the Linux C library.
/// A universal Mach-O file needs a disjoint, matching slice for each of its two architectures.
///
/// # Errors
///
/// Refuse a short header, an unsupported image or a malformed architecture table.
pub fn architectures(
    file: &mut (impl std::io::Read + std::io::Seek),
    len: u64,
) -> Result<(&'static str, Option<&'static str>), Broken> {
    use std::io::SeekFrom;
    let invalid = Broken("invalid or unsupported 64-bit release image");
    let mut read = |at, bytes: &mut [u8]| {
        file.seek(SeekFrom::Start(at))
            .and_then(|_| file.read_exact(bytes))
            .map_err(|_| invalid)
    };
    let mut header = [0; 64];
    read(0, &mut header)?;
    let mach = |bytes: &[u8]| match bytes {
        [0xcf, 0xfa, 0xed, 0xfe, cpu, 0, 0, 1, _, _, _, _, 2 | 6 | 8, 0, 0, 0, ..] => match cpu {
            12 => Ok("aarch64-apple-darwin"),
            7 => Ok("x86_64-apple-darwin"),
            _ => Err(invalid),
        },
        _ => Err(invalid),
    };
    let single = match &header {
        [0x7f, b'E', b'L', b'F', 2, 1, 1, ..] if matches!(&header[16..18], [2 | 3, 0]) => match &header[18..20] {
            [62, 0] => "x86_64-unknown-linux",
            [183, 0] => "aarch64-unknown-linux",
            _ => return Err(invalid),
        },
        [b'M', b'Z', ..] => {
            let at = crate::format::coff::number(&header, 60).ok_or(invalid)? as u64;
            if at < 64 || at + 26 > len {
                return Err(invalid);
            }
            let mut pe = [0; 26];
            read(at, &mut pe)?;
            if !pe.starts_with(b"PE\0\0") || pe[22] & 2 == 0 || pe[24..] != [11, 2] {
                return Err(invalid);
            }
            match &pe[4..6] {
                [0x64, 0x86] => "x86_64-pc-windows-msvc",
                [0x64, 0xaa] => "aarch64-pc-windows-msvc",
                _ => return Err(invalid),
            }
        }
        [0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2, ..] => {
            let mut slices = [(0, 0, ""); 2];
            for (slot, row) in slices.iter_mut().zip(header[8..48].as_chunks::<20>().0) {
                let field = |at| {
                    row.get(at..at + 4)
                        .and_then(|b| b.try_into().ok())
                        .map(u32::from_be_bytes)
                        .ok_or(invalid)
                };
                let at = u64::from(field(8)?);
                let size = u64::from(field(12)?);
                let align = field(16)?;
                if size < 32 || at < 48 || at + size > len || align > 31 || !at.is_multiple_of(1 << align) {
                    return Err(invalid);
                }
                let mut inner = [0; 32];
                read(at, &mut inner)?;
                if crate::format::coff::number(&inner, 4) != Some(field(0)? as usize)
                    || crate::format::coff::number(&inner, 8) != Some(field(4)? as usize)
                {
                    return Err(invalid);
                }
                *slot = (at, at + size, mach(&inner)?);
            }
            slices.sort_unstable();
            if slices[0].1 > slices[1].0 || slices[0].2 == slices[1].2 {
                return Err(invalid);
            }
            return Ok((slices[0].2, Some(slices[1].2)));
        }
        _ => mach(&header)?,
    };
    Ok((single, None))
}

/// Read the object column of an LLD map. Use the first contributing section line for the input ID.
/// LLD can name the same input for several sections. Symbol and output lines are separate columns.
///
/// # Errors
///
/// Reject unknown layouts, empty maps, malformed rows and excess inputs.
pub fn lld_map(map: &str, windows: bool) -> Result<BTreeMap<Sha256, &str>, Broken> {
    let invalid = Broken("expected a complete LLD section map for this release");
    if map.len() > MAP_LIMIT || !map.ends_with('\n') {
        return Err(invalid);
    }
    let mut lines = map.lines();
    let title = if windows {
        "Address  Size     Align Out     In      Symbol"
    } else {
        "             VMA              LMA     Size Align Out     In      Symbol"
    };
    if lines.next() != Some(title) {
        return Err(invalid);
    }
    let start = title.find("Out").ok_or(invalid)?;
    let mut inputs = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut section = false;
    for line in lines {
        let (numbers, field) = line.split_at_checked(start).ok_or(invalid)?;
        let mut words = numbers.split_ascii_whitespace();
        for _ in 0..if windows { 2 } else { 3 } {
            u64::from_str_radix(words.next().ok_or(invalid)?, 16).map_err(|_| invalid)?;
        }
        words.next().ok_or(invalid)?.parse::<u32>().map_err(|_| invalid)?;
        if words.next().is_some() || field.trim().is_empty() {
            return Err(invalid);
        }
        if !field.starts_with(' ') {
            section = true;
            continue;
        }
        if !section {
            return Err(invalid);
        }
        let field = field.strip_prefix("        ").ok_or(invalid)?;
        if field.starts_with("        ") {
            continue;
        }
        let (path, part) = field
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once(":("))
            .ok_or(invalid)?;
        if path.is_empty() || path.starts_with(' ') || path.chars().any(char::is_control) || part.is_empty() {
            return Err(invalid);
        }
        if path == "<internal>" || !seen.insert(path) {
            continue;
        }
        if inputs.len() == ROWS || inputs.insert(Sha256::of(line.as_bytes()), path).is_some() {
            return Err(invalid);
        }
    }
    if inputs.is_empty() {
        return Err(invalid);
    }
    Ok(inputs)
}

pub(crate) fn paths<'a>(map: &'a [u8], target: &str) -> Result<BTreeMap<Sha256, &'a str>, Broken> {
    if target.ends_with("-apple-darwin") {
        apple_map(map, target)
    } else {
        lld_map(
            std::str::from_utf8(map).map_err(|_| Broken("expected a UTF-8 LLD map"))?,
            target.ends_with("-windows-msvc"),
        )
    }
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
        map: &'a [u8],
        items: &'a str,
        export: Option<&'a str>,
    ) -> Result<Bound<'a>, Broken> {
        if artifact != self.artifact
            || Sha256::of(map) != self.map
            || Sha256::of(items.as_bytes()) != self.inventory
            || export.map(|s| Sha256::of(s.as_bytes())) != self.calls
        {
            return Err(Broken(
                "the binary or detached release evidence differs from the receipt",
            ));
        }
        let paths = paths(map, self.target)?;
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
