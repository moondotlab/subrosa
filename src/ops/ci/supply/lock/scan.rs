//! Record executable findings with the lock graph. Each directory and file joins the engine's input ledger.

use super::{Cx, Entry, Failure, Root, Source, invalid};
use crate::{
    digest::Sha256,
    engine::inputs::{DirEntries, RealPath},
    format::state::persist,
    project::{self, supply::Scan},
    sys::fs::EntryKind,
};

#[derive(Debug, Default)]
pub(in crate::ops::ci::supply) struct ResultSet {
    pub(in crate::ops::ci::supply) bypass: Option<usize>,
    pub(in crate::ops::ci::supply) matched: bool,
    pub(in crate::ops::ci::supply) issues: Vec<(String, String)>,
}
persist!(ResultSet {
    bypass,
    matched,
    issues
});

fn detect(path: &str, bytes: &[u8], scan: &Scan) -> Option<&'static str> {
    if path
        .rsplit_once('.')
        .is_some_and(|(_, ext)| scan.extensions.binary_search_by(|s| s.as_str().cmp(ext)).is_ok())
    {
        return Some("denied-by-extension");
    }
    let header = bytes.first_chunk::<16>()?;
    if header.starts_with(b"#!") {
        let prefix = &bytes[..bytes.len().min(256)];
        let end = prefix.iter().position(|&b| b == b'\n')?;
        let line = std::str::from_utf8(&prefix[2..end]).ok()?;
        if (path.ends_with(".rs") && line.starts_with('[')) || line.trim().is_empty() {
            return None;
        }
        return Some("detected-executable-script");
    }
    let native = header.starts_with(b"\x7fELF")
        || header.starts_with(b"MZ")
        || matches!(
            &header[..4],
            b"\xce\xfa\xed\xfe"
                | b"\xcf\xfa\xed\xfe"
                | b"\xfe\xed\xfa\xce"
                | b"\xfe\xed\xfa\xcf"
                | b"\xca\xfe\xba\xbe"
                | b"\xca\xfe\xba\xbf"
        );
    (native || scan.archives && header.starts_with(b"!<arch>\n")).then_some("detected-executable")
}

pub(super) async fn files(
    cx: &mut Cx<'_>,
    root: &Root,
    entry: &Entry,
    scan: &Scan,
    script: Option<&str>,
) -> Result<Box<ResultSet>, Failure> {
    let dir = match &entry.source {
        Source::Path(_) => root.dir.join(&entry.dir),
        _ => cx
            .store()
            .ok_or_else(|| invalid("missing store for the executable scan".into()))?
            .join(&entry.dir),
    };
    let missing = || invalid(format!("cannot inspect all build inputs of `{}`", entry.name));
    let canonical = cx.get::<RealPath>(&dir).await?;
    let base = canonical.as_ref().as_ref().ok_or_else(missing)?;
    let mut result = Box::<ResultSet>::default();
    result.bypass = scan
        .bypass
        .iter()
        .position(|r| r.package == entry.name && r.version.as_ref().is_none_or(|req| req.matches(&entry.version)));
    let rule = result.bypass.map(|i| &scan.bypass[i]);
    if let (Some(hash), Some(path)) = (rule.and_then(|r| r.script), script) {
        let file = base.join(path);
        if !cx
            .get::<RealPath>(&file)
            .await?
            .as_ref()
            .as_ref()
            .is_some_and(|p| p.starts_with(base))
        {
            return Err(missing());
        }
        let bytes = cx.take(&file).await?.ok_or_else(missing)?;
        result.matched = Sha256::of(&bytes) == hash;
        if !result.matched {
            result.issues.push((
                "build-checksum-mismatch".into(),
                format!("review the changed build script `{path}`"),
            ));
        } else if rule.is_some_and(|r| r.features.is_empty()) {
            return Ok(result);
        }
    }
    let paths = rule.map_or(&[][..], |r| r.paths.as_slice());
    let globs = rule.map_or(&[][..], |r| r.globs.as_slice());
    let mut used = vec![false; paths.len() + globs.len()];
    let mut pending = vec![String::new()];
    let mut remaining = 262_144_u32;
    while let Some(prefix) = pending.pop() {
        let directory = base.join(&prefix);
        let listing = cx.get::<DirEntries>(&directory).await?;
        let entries = listing.as_ref().as_ref().ok_or_else(missing)?;
        for e in entries {
            remaining = remaining
                .checked_sub(1)
                .ok_or_else(|| invalid("the build scan exceeds 262144 entries per package".into()))?;
            let name = e.name.to_str().ok_or_else(missing)?;
            if prefix.is_empty() && name == ".git" && matches!(entry.source, Source::Git { .. }) {
                continue;
            }
            let path = format!("{prefix}{name}");
            let file = directory.join(e.name);
            if cx.get::<RealPath>(&file).await?.as_deref() != Some(file.as_path()) {
                return Err(invalid(format!(
                    "cannot verify a link in the build inputs of `{}`: `{path}`",
                    entry.name
                )));
            }
            match e.kind {
                EntryKind::Dir => {
                    pending.push(format!("{path}/"));
                    continue;
                }
                EntryKind::Other => return Err(missing()),
                EntryKind::File => {}
            }
            let allowed = paths.iter().position(|(p, _)| p == &path);
            if let Some(i) = allowed {
                used[i] = true;
                if paths[i].1.is_none() {
                    continue;
                }
            }
            let mut skip = false;
            for (i, pattern) in globs.iter().enumerate() {
                if project::glob(pattern, &path) {
                    used[paths.len() + i] = true;
                    skip = true;
                }
            }
            if skip {
                continue;
            }
            let bytes = cx.take(&file).await?.ok_or_else(missing)?;
            let issue = if let Some(hash) = allowed.and_then(|i| paths[i].1) {
                (Sha256::of(&bytes) != hash).then_some("checksum-mismatch")
            } else {
                detect(&path, &bytes, scan)
            };
            if let Some(code) = issue {
                result
                    .issues
                    .push((code.into(), format!("inspect `{path}` before allowing it in the build")));
            }
        }
    }
    for (i, _) in used.into_iter().enumerate().filter(|(_, hit)| !*hit) {
        let (code, pattern) = if i < paths.len() {
            ("unmatched-path-bypass", &paths[i].0)
        } else {
            ("unmatched-glob", &globs[i - paths.len()])
        };
        result
            .issues
            .push((code.into(), format!("remove the unused build exception `{pattern}`")));
    }
    Ok(result)
}
