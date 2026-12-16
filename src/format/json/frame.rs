//! JSON messages with a decimal Content-Length in bytes. All header lines end in CRLF.
//! The header occupies at most 8 KiB. Only the caller supplies the body limit.

use std::io::{self, BufRead, Read};

/// Read one frame. An empty stream ends between messages. Reject ambiguous lengths and truncated bodies.
pub fn frame(input: &mut impl BufRead, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid message header");
    let mut header = input.by_ref().take(8192);
    let mut line = Vec::new();
    let mut length = None;
    loop {
        line.clear();
        if header.read_until(b'\n', &mut line)? == 0 && header.limit() == 8192 {
            return Ok(None);
        }
        let field = line.strip_suffix(b"\r\n").ok_or_else(invalid)?;
        if field.is_empty() {
            break;
        }
        let (name, value) = std::str::from_utf8(field)
            .ok()
            .filter(|field| field.is_ascii())
            .and_then(|field| field.split_once(':'))
            .ok_or_else(invalid)?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(invalid());
        }
        if name.eq_ignore_ascii_case("Content-Length") {
            let value = value.trim_ascii();
            if length.is_some() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid());
            }
            length = Some(value.parse::<usize>().map_err(|_| invalid())?);
        }
    }
    let bytes = length
        .filter(|n| *n <= limit.min(super::MAX_BYTES))
        .ok_or_else(invalid)?;
    let mut message = Vec::with_capacity(bytes.min(8192));
    input.take(bytes as u64).read_to_end(&mut message)?;
    if message.len() != bytes {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Some(message))
}
