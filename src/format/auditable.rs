//! The cargo-auditable dependency inventory. An inventory describes Rust packages. It cannot prove which objects a linker included.

use super::{
    archive,
    coff::{number, word},
    gzip,
    json::{self, Event, Reader},
    lock::cargo::Locked,
    semver::Version,
};

/// The package list and its dependency indices. Identity stays local to the inventory.
#[derive(Debug, PartialEq, Eq)]
pub struct Inventory {
    /// The package at each inventory index.
    pub packages: Vec<Locked>,
    /// The indices of the dependencies of each package.
    pub dependencies: Vec<Vec<usize>>,
    /// The index of the executable package.
    pub root: usize,
}

/// Reads a single cargo-auditable v0 inventory without running the binary. Only crates.io entries identify a registry.
/// Returns `None` for missing, invalid or oversized evidence. The binary limit is 64 MiB. The JSON limit is 8 MiB.
#[must_use]
pub fn read(data: &[u8]) -> Option<Inventory> {
    (data.len() <= super::MAX_BYTES).then_some(())?;
    let section = match data {
        [0x7f, b'E', b'L', b'F', 2, 1, ..] => data.get(archive::elf(data, b".dep-v0\0")?)?,
        [0xcf, 0xfa, 0xed, 0xfe, ..] => data.get(archive::mach(data, b".dep-v0\0\0\0\0\0\0\0\0\0")?)?,
        [b'M', b'Z', ..] => pe(data)?,
        _ => return None,
    };
    inventory(&gzip::zlib(section, 8 << 20)?)
}

/// The PE section table follows the optional header. The virtual size excludes file alignment padding.
fn pe(data: &[u8]) -> Option<&[u8]> {
    let header = data.get(number(data, 60)?..)?.strip_prefix(b"PE\0\0")?;
    let table = header.get(20 + usize::from(word(header, 16)?)..)?;
    let mut section = None;
    for entry in table.get(..usize::from(word(header, 2)?) * 40)?.as_chunks::<40>().0 {
        if entry.starts_with(b".dep-v0\0") {
            let size = number(entry, 8)?;
            if section.is_some() || size > number(entry, 16)? {
                return None;
            }
            section = Some(data.get(number(entry, 20)?..)?.get(..size)?);
        }
    }
    section
}

fn inventory(bytes: &[u8]) -> Option<Inventory> {
    let mut reader = json::object(bytes)?;
    let mut packages = None;
    let mut edges = Vec::new();
    let mut root = None;
    while let Some(key) = reader.next_key()? {
        if key != "packages" {
            reader.skip_value().ok()?;
            continue;
        }
        if packages.is_some() || reader.next_event().ok()?? != Event::ArrayStart {
            return None;
        }
        packages = Some(reader.array(|reader, event| {
            (event == Event::ObjectStart).then_some(())?;
            let (package, executable, dependencies) = package(reader)?;
            if executable && root.replace(edges.len()).is_some() {
                return None;
            }
            edges.push(dependencies);
            Some(package)
        })?);
    }
    if reader.next_event().ok()?.is_some() {
        return None;
    }
    // Remove each package once all its parents have gone. A cycle leaves at least one package behind.
    let mut parents = vec![0usize; edges.len()];
    for &child in edges.iter().flatten() {
        *parents.get_mut(child)? += 1;
    }
    let mut ready: Vec<_> = (0..parents.len()).filter(|&i| parents[i] == 0).collect();
    while let Some(index) = ready.pop() {
        for &child in &edges[index] {
            parents[child] -= 1;
            if parents[child] == 0 {
                ready.push(child);
            }
        }
    }
    parents.iter().all(|&n| n == 0).then_some(Inventory {
        packages: packages?,
        dependencies: edges,
        root: root?,
    })
}

fn package(reader: &mut Reader<'_>) -> Option<(Locked, bool, Vec<usize>)> {
    let (mut name, mut version, mut source) = (None, None, None);
    let (mut root, mut dependencies, mut kind) = (None, None, None);
    while let Some(key) = reader.next_key()? {
        match &*key {
            "name" if name.is_none() => name = Some(reader.next_string::<String>()?),
            "version" if version.is_none() => version = Some(Version::parse(&reader.next_string::<String>()?).ok()?),
            "source" if source.is_none() => source = Some(reader.next_string::<String>()?),
            "kind" if kind.is_none() => {
                kind = Some(reader.next_string::<String>()?);
                matches!(kind.as_deref(), Some("runtime" | "build")).then_some(())?;
            }
            "root" if root.is_none() => root = Some(reader.next_bool()?),
            "dependencies" if dependencies.is_none() => {
                (reader.next_event().ok()?? == Event::ArrayStart).then_some(())?;
                dependencies = Some(reader.array(|_, event| match event {
                    Event::Number(value) => usize::try_from(value.as_u64()?).ok(),
                    _ => None,
                })?);
            }
            "name" | "version" | "source" | "kind" | "root" | "dependencies" => return None,
            _ => reader.skip_value().ok()?,
        }
    }
    let name = name?;
    crate::project::is_crate_name(&name, false).then_some(())?;
    let package = Locked {
        name,
        version: version?,
        source: (source? == "crates.io").then(|| "sparse+https://index.crates.io/".to_owned()),
        checksum: None,
        dependencies: Vec::new(),
    };
    Some((package, root.unwrap_or(false), dependencies.unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo-audit reads both entries from each format. A missing section or corrupt Adler-32 must never pass as an empty inventory.
    #[test]
    fn embedded_inventory_requires_an_intact_section() {
        for (bytes, end) in [
            (&include_bytes!("../../fuzz/corpus/coff/auditable-elf")[..], None),
            (&include_bytes!("../../fuzz/corpus/coff/auditable-macho")[..], None),
            (&include_bytes!("../../fuzz/corpus/coff/auditable-exe")[..], Some(512)),
        ] {
            let inventory = read(bytes).unwrap();
            assert_eq!(inventory.root, 0);
            assert_eq!(inventory.dependencies, [vec![1], vec![]]);
            let actual: Vec<_> = inventory
                .packages
                .iter()
                .map(|p| (p.name.as_str(), p.version.to_string(), p.source.as_deref()))
                .collect();
            assert_eq!(
                actual,
                [
                    ("tool", "1.0.0".to_owned(), None),
                    (
                        "aws-smithy-json",
                        "0.62.5".to_owned(),
                        Some("sparse+https://index.crates.io/")
                    ),
                ]
            );
            let mut damaged = bytes.to_vec();
            let last = end.map_or(bytes.len() - 1, |offset| offset + number(bytes, 400).unwrap() - 1);
            damaged[last] ^= 1;
            assert_eq!(read(&damaged), None);
            assert_eq!(read(&bytes[..last]), None);
        }
    }

    /// Auditable v0 requires one root and an acyclic graph. Invalid references cannot certify a package list.
    #[test]
    fn invalid_dependency_graphs_are_not_inventories() {
        for invalid in [
            &include_bytes!("../../fuzz/corpus/coff/auditable-cycle")[..],
            &include_bytes!("../../fuzz/corpus/coff/auditable-two-roots")[..],
            &include_bytes!("../../fuzz/corpus/coff/auditable-broken-edge")[..],
        ] {
            assert_eq!(read(invalid), None);
        }
    }
}
