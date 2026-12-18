//! Transfer the original link inputs from each release builder to the protected signer.

use super::{Trust, incomplete, publish, visit_objects};
use crate::{diagnostic::Diagnostic, digest::Sha256, format::log::link, store};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};

/// Seal a private link archive or open it on the signing host. Bind it to one rehearsal and target.
///
/// # Errors
///
/// Reject missing keys, invalid ciphertext, unavailable entropy and authentication failures.
pub fn transfer_links(seal: bool, context: &[u8], data: &[u8]) -> Result<Vec<u8>, &'static str> {
    use rscrypto::{
        Aead, Aes256Gcm, Aes256GcmKey,
        aead::{Nonce96, expert::AeadWithNonce},
    };
    let key = std::env::var("SUBROSA_LINK_TRANSPORT_KEY")
        .ok()
        .filter(|s| s.len() == 64)
        .and_then(|s| crate::digest::unhex(&s))
        .ok_or("expected a 32-byte link transport key")?;
    let cipher = Aes256Gcm::new(&Aes256GcmKey::from_bytes(key));
    if seal {
        let length = data
            .len()
            .checked_add(Aes256Gcm::TAG_SIZE + 12)
            .ok_or("oversized link archive")?;
        let mut sealed = vec![0; length];
        let (output, nonce) = sealed.split_last_chunk_mut::<12>().ok_or("short link archive")?;
        if !crate::sys::entropy::fill(nonce) {
            return Err("cannot generate a link archive nonce");
        }
        cipher
            .encrypt(&Nonce96::from_bytes(*nonce), context, data, output)
            .map_err(|_| "cannot encrypt the link archive")?;
        Ok(sealed)
    } else {
        let (sealed, nonce) = data.split_last_chunk::<12>().ok_or("short link archive")?;
        cipher
            .decrypt_to_vec(&Nonce96::from_bytes(*nonce), context, sealed)
            .map_err(|_| "cannot authenticate the link archive for this rehearsal and target")
    }
}

// A foreign map can contain an absolute path or a Windows drive name. Never resolve either on the signing host.
fn retained(dir: &Path, name: &str) -> PathBuf {
    dir.join(Sha256::of(name.as_bytes()).hex().digits(64))
}

// A COFF map can name a member without its library. Look only in the libraries LLD recorded for this link.
fn coff_objects(
    archive: &Path,
    paths: &BTreeMap<Sha256, &str>,
    dir: &Path,
) -> Result<BTreeMap<String, String>, Diagnostic> {
    use crate::format::tar::{Event, Reader};
    let problem = |e: io::Error| incomplete(format!("cannot read the LLD inputs: {e}"));
    let tar =
        store::read_document(archive, 512 << 20, || io::Error::other("LLD inputs exceed 512 MiB")).map_err(problem)?;
    let mut reader = Reader::default();
    let mut libraries = Vec::new();
    let mut selected = false;
    reader
        .read(&tar, &mut |event| match event {
            Event::Entry(entry) => {
                selected = entry.path.to_ascii_lowercase().ends_with(b".lib") || entry.path.ends_with(b".rlib");
                if selected {
                    libraries.push((entry.path.to_vec(), Vec::new()));
                }
            }
            Event::Data(bytes) if selected => {
                if let Some((_, library)) = libraries.last_mut() {
                    library.extend_from_slice(bytes);
                }
            }
            _ => {}
        })
        .and_then(|()| reader.finish())
        .map_err(|e| incomplete(e.rule))?;
    drop(tar);
    let names: BTreeSet<_> = paths.values().copied().collect();
    let mut sources = BTreeMap::new();
    for (path, bytes) in libraries {
        let library = std::str::from_utf8(&path).map_err(|_| incomplete("invalid COFF library path"))?;
        let (members, _) = crate::format::archive::members(&mut io::Cursor::new(&bytes))
            .map_err(|e| incomplete(format!("cannot read the COFF library `{library}`: {e}")))?;
        for member in members {
            let Ok(name) = std::str::from_utf8(&member.name) else {
                continue;
            };
            if !names.contains(name) {
                continue;
            }
            if sources.insert(name.to_owned(), format!("{library}({name})")).is_some() || Path::new(name).is_file() {
                return Err(incomplete(format!("ambiguous COFF input `{name}`")));
            }
            std::fs::write(retained(dir, name), &bytes[member.body]).map_err(problem)?;
        }
    }
    Ok(sources)
}

/// Keep one copy of each original input. Return each map ID, object digest and source name.
///
/// # Errors
///
/// Reject an invalid map, missing inputs, ambiguous archive members or a failed copy.
pub fn retain_link(
    map: &[u8],
    target: &str,
    dir: &Path,
    reproduction: Option<&Path>,
) -> Result<Vec<(Sha256, Sha256, String)>, Diagnostic> {
    let paths = link::paths(map, target).map_err(|e| incomplete(e.0))?;
    let mut sources = reproduction
        .map(|tar| coff_objects(tar, &paths, dir))
        .transpose()?
        .unwrap_or_default();
    let mut hashes = BTreeMap::new();
    let mut remaining = 1_u64 << 30;
    visit_objects(
        paths.iter().map(|(&id, &name)| (name, id)),
        |name| {
            let problem = |e: io::Error| incomplete(format!("cannot retain `{name}`: {e}"));
            let file = retained(dir, name);
            if sources.contains_key(name) {
                return Ok(file);
            }
            let source = crate::sys::fs::real(Path::new(name)).map_err(problem)?;
            let size = std::fs::metadata(&source).map_err(problem)?.len();
            remaining = remaining
                .checked_sub(size)
                .filter(|_| size <= 256 << 20)
                .ok_or_else(|| incomplete("expected at most 256 MiB per input and 1 GiB per image"))?;
            std::fs::copy(source, &file).map_err(problem)?;
            Ok(file)
        },
        |id, hash, _, _| {
            hashes.insert(id, hash);
            Ok(())
        },
    )?;
    paths
        .into_iter()
        .map(|(id, name)| {
            let hash = hashes.remove(&id).ok_or_else(|| incomplete("missing link input"))?;
            Ok((id, hash, sources.remove(name).unwrap_or_else(|| name.to_owned())))
        })
        .collect()
}

/// Sign a release image after checking each input against the copy from its original link.
///
/// # Errors
///
/// Reject mismatched, incomplete or unreadable evidence and any signing failure.
pub fn sign_retained(binary: &Path, path: &Path, trust: &str, dir: &Path) -> Result<usize, Diagnostic> {
    publish(&Trust::parse(trust)?, binary, path, |name| Ok(retained(dir, name)))
}
