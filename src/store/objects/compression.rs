//! Darwin reads LZBITMAP blocks through the ordinary file descriptor.
//! The caller verifies that view before it replaces the compiler's file.

use std::{
    ffi::CStr,
    fs::File,
    io::Read as _,
    os::{
        fd::AsRawFd as _,
        unix::fs::{FileExt as _, OpenOptionsExt as _},
    },
    path::Path,
};

use crate::sys::rt::Budget;

const LZBITMAP: u32 = 0x702;
pub(super) const BLOCK: usize = 64 * 1024;
const FORK: &CStr = c"com.apple.ResourceFork";
const HEADER: &CStr = c"com.apple.decmpfs";

#[link(name = "compression")]
#[expect(unsafe_code, reason = "Darwin supplies the LZBITMAP encoder")]
unsafe extern "C" {
    safe fn compression_encode_scratch_buffer_size(algorithm: u32) -> usize;
    fn compression_encode_buffer(
        dst: *mut u8,
        capacity: usize,
        src: *const u8,
        length: usize,
        scratch: *mut u8,
        algorithm: u32,
    ) -> usize;
}

/// A short read or a missing attribute makes the old encoding unusable.
#[expect(unsafe_code, reason = "Darwin hides the compression attributes from ordinary reads")]
fn get(file: &File, name: &CStr, bytes: &mut [u8], at: u32) -> bool {
    // SAFETY: the file and name stay live. Darwin receives the exact writable extent of the slice.
    let n = unsafe {
        libc::fgetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            at,
            libc::XATTR_SHOWCOMPRESSION,
        )
    };
    usize::try_from(n) == Ok(bytes.len())
}

/// Compare through Darwin's normal reader. A literal block can have one extra marker byte.
fn reuse(file: &File, at: u64, bytes: &[u8], start: u32, end: u32, buffer: &mut [u8]) -> Option<usize> {
    let size = usize::try_from(end.checked_sub(start)?).ok()?;
    if size == 0 || size > bytes.len() + 1 {
        return None;
    }
    let old = buffer.get_mut(..bytes.len())?;
    file.read_exact_at(old, at).ok()?;
    (old == bytes && get(file, FORK, buffer.get_mut(..size)?, start)).then_some(size)
}

/// Darwin stores a small payload inline (type 13). Type 14 starts the resource fork with one little-endian
/// u32 offset per 64 KiB block and a final end offset. The 64 MiB input limit bounds the table at 4,100 bytes.
#[expect(
    unsafe_code,
    reason = "Darwin encodes bounded blocks and installs the attributes on a private file"
)]
pub(super) fn write(input: &mut File, path: &Path, len: u64, budget: &Budget, previous: Option<File>) -> Option<()> {
    let size = compression_encode_scratch_buffer_size(LZBITMAP);
    if size == 0 || size > 768 * 1024 {
        return None;
    }
    let mut scratch = budget.vec::<u8>(size).ok()?;
    let mut buffers = budget.vec(2 * (BLOCK + 1)).ok()?;
    buffers.resize(2 * (BLOCK + 1), 0u8);
    let (raw, encoded) = buffers.split_at_mut(BLOCK + 1);
    raw[0] = 0xff; // Darwin's marker for a block that did not shrink.
    let mut left = usize::try_from(len).ok()?;
    let table = (left.div_ceil(BLOCK) + 1) * 4;
    let mut offsets = budget.vec(table).ok()?;
    let mut offset = u32::try_from(table).ok()?;
    offsets.resize(table, 0u8);

    let file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .ok()?;
    let fd = file.as_raw_fd();
    let set = |name: &CStr, bytes: &[u8], at| {
        // SAFETY: the descriptor remains open. Darwin borrows the name and the given byte range.
        let result = unsafe { libc::fsetxattr(fd, name.as_ptr(), bytes.as_ptr().cast(), bytes.len(), at, 0) };
        (result == 0).then_some(())
    };
    // XNU's decmpfs header holds the magic, type and logical length in little-endian order.
    let mut header = [0u8; 3802]; // MAX_DECMPFS_XATTR_SIZE
    header[..4].copy_from_slice(b"fpmc");
    header[4..8].copy_from_slice(&14u32.to_le_bytes());
    header[8..16].copy_from_slice(&len.to_le_bytes());
    // Consume each old offset before replacing it. A changed block can shift every later block.
    let previous = previous.filter(|file| {
        let mut old = [0u8; 16];
        get(file, HEADER, &mut old, 0)
            && old == header[..16]
            && get(file, FORK, &mut offsets, 0)
            && offsets.starts_with(&offset.to_le_bytes())
    });
    let mut start = offset;
    offsets[..4].copy_from_slice(&offset.to_le_bytes());
    let mut used = 16;
    for entry in offsets[4..].as_chunks_mut::<4>().0 {
        let count = left.min(BLOCK);
        let bytes = &mut raw[1..=count];
        input.read_exact(bytes).ok()?;
        let end = u32::from_le_bytes(*entry);
        let reused = previous
            .as_ref()
            .and_then(|file| reuse(file, len - left as u64, bytes, start, end, encoded));
        start = end;
        // SAFETY: the buffers do not overlap. The encoder has its requested scratch capacity for every call.
        let n = reused.unwrap_or_else(|| unsafe {
            compression_encode_buffer(
                encoded.as_mut_ptr(),
                count,
                bytes.as_ptr(),
                count,
                scratch.as_mut_ptr(),
                LZBITMAP,
            )
        });
        let block = if n == 0 { &raw[..=count] } else { encoded.get(..n)? };
        if len <= BLOCK as u64 && used + block.len() <= header.len() {
            header[4..8].copy_from_slice(&13u32.to_le_bytes());
            used += block.len();
            header[16..used].copy_from_slice(block);
            break;
        }
        set(FORK, block, offset)?;
        offset = offset.checked_add(u32::try_from(block.len()).ok()?)?;
        *entry = offset.to_le_bytes();
        left -= count;
    }
    if used == 16 {
        set(FORK, &offsets, 0)?;
    }
    set(HEADER, &header[..used], 0)?;
    // SAFETY: this descriptor owns the new file. Only the completed payload gets the compressed flag.
    (unsafe { libc::fchflags(fd, libc::UF_COMPRESSED) } == 0).then_some(())
}
