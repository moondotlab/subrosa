//! Darwin reads LZBITMAP blocks through the ordinary file descriptor.
//! The caller verifies that view before it replaces the compiler's file.

use std::{
    ffi::CStr,
    fs::File,
    io::Read as _,
    os::{fd::AsRawFd as _, unix::fs::OpenOptionsExt as _},
    path::Path,
};

use crate::sys::rt::Budget;

const LZBITMAP: u32 = 0x702;
const BLOCK: usize = 64 * 1024;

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

/// Darwin stores a small payload inline (type 13). Type 14 starts the resource fork with one little-endian
/// u32 offset per 64 KiB block and a final end offset. The 64 MiB input limit bounds the table at 4,100 bytes.
#[expect(
    unsafe_code,
    reason = "Darwin encodes bounded blocks and installs the attributes on a private file"
)]
pub(super) fn write(input: &mut File, path: &Path, len: u64, budget: &Budget) -> Option<()> {
    const FORK: &CStr = c"com.apple.ResourceFork";
    let size = compression_encode_scratch_buffer_size(LZBITMAP);
    if size == 0 || size > 768 * 1024 {
        return None;
    }
    let mut scratch = budget.vec::<u8>(size).ok()?;
    let mut buffers = budget.vec(2 * BLOCK + 1).ok()?;
    buffers.resize(2 * BLOCK + 1, 0u8);
    let (raw, encoded) = buffers.split_at_mut(BLOCK + 1);
    raw[0] = 0xff; // Darwin's marker for a block that did not shrink.
    let mut left = usize::try_from(len).ok()?;
    let table = (left.div_ceil(BLOCK) + 1) * 4;
    let mut offsets = budget.vec(table).ok()?;
    let mut offset = u32::try_from(table).ok()?;
    offsets.extend_from_slice(&offset.to_le_bytes());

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
    let mut used = 16;
    while left != 0 {
        let count = left.min(BLOCK);
        let bytes = &mut raw[1..=count];
        input.read_exact(bytes).ok()?;
        // SAFETY: the buffers do not overlap. The encoder has its requested scratch capacity for every call.
        let n = unsafe {
            compression_encode_buffer(
                encoded.as_mut_ptr(),
                count,
                bytes.as_ptr(),
                count,
                scratch.as_mut_ptr(),
                LZBITMAP,
            )
        };
        let block = if n == 0 { &raw[..=count] } else { encoded.get(..n)? };
        if len <= BLOCK as u64 && used + block.len() <= header.len() {
            header[4..8].copy_from_slice(&13u32.to_le_bytes());
            used += block.len();
            header[16..used].copy_from_slice(block);
            break;
        }
        set(FORK, block, offset)?;
        offset = offset.checked_add(u32::try_from(block.len()).ok()?)?;
        offsets.extend_from_slice(&offset.to_le_bytes());
        left -= count;
    }
    if used == 16 {
        set(FORK, &offsets, 0)?;
    }
    set(c"com.apple.decmpfs", &header[..used], 0)?;
    // SAFETY: this descriptor owns the new file. Only the completed payload gets the compressed flag.
    (unsafe { libc::fchflags(fd, libc::UF_COMPRESSED) } == 0).then_some(())
}
