//! What the chunks of a WebP say before a pixel is read (issue #287). The decoder (`image-webp` 0.2.5) takes its memory from three sizes in the
//! file: the header of the file, the header of each frame inside it (`VP8 `, `VP8L`), and the length a metadata chunk claims (`EXIF`, `ICCP`).
//! It compares a frame with the file only after it has read the frame's pixels. In a plain WebP the frame is the file, so its size is the one
//! `read_with` checks; an extended one (`VP8X`) can say 10 by 10 and hold a frame of 268 million pixels, so [`sound`] checks its chunks first.
//! What a lossless frame asks for in its packed data, whatever its size, is counted by [`fit`] (issue #1083).

use super::super::{too_large, MOST_PIXELS};
use headla_core::files::lossless::{tables, DAMAGED};
use headla_core::files::sniff::{sniff, webp_frame};

/// The chunks the decoder reads for a still picture: one that claims more bytes than the file has is refused.
const READ: [&[u8]; 5] = [b"VP8 ", b"VP8L", b"ALPH", b"EXIF", b"ICCP"];

/// Is this an animation? An extended WebP says it in its first chunk, `VP8X`, whose flags are byte 20 of the file (bit 1).
pub fn moves(bytes: &[u8]) -> bool {
    extended(bytes) && bytes.get(20).is_some_and(|flags| flags & 2 != 0)
}

/// Does the file have the extended head, which names the blocks in it?
pub fn extended(bytes: &[u8]) -> bool {
    bytes.get(12..16) == Some(b"VP8X")
}

/// The chunks of a WebP to the end of the bytes (the decoder stops there or before): (kind, body), without a body when it claims more bytes than
/// there are. A body of an odd length has one more byte after it.
pub fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], Option<&[u8]>)> {
    let mut rest = bytes.get(12..).unwrap_or_default();
    std::iter::from_fn(move || {
        let (kind, after) = rest.split_at_checked(4)?;
        let (len, after) = after.split_first_chunk::<4>()?;
        let len = u32::from_le_bytes(*len) as usize;
        let body = after.get(..len);
        rest = after.get(len + len % 2..).unwrap_or_default();
        Some((kind, body))
    })
}

/// `bytes`, when the decoder can be given them: an extended WebP is a still picture, every frame in it has the size the file says, and every
/// chunk the decoder reads is all there. An error says what is wrong.
pub fn sound(bytes: &[u8]) -> Result<&[u8], &'static str> {
    if !extended(bytes) {
        return Ok(bytes);
    }
    let size = sniff(bytes).and_then(|s| s.size).ok_or(DAMAGED)?;
    if moves(bytes) || chunks(bytes).any(|(kind, _)| kind == b"ANMF") {
        return Err("it is an animation");
    }
    for (kind, body) in chunks(bytes).filter(|(kind, _)| READ.contains(kind)) {
        let body = body.ok_or(DAMAGED)?;
        if kind.starts_with(b"VP8") && webp_frame(kind, body) != Some(size) {
            return Err("the picture in it has another size than the file says");
        }
    }
    Ok(bytes)
}

/// `bytes`, when the decoder can build the tables of the lossless frames in `bytes` (the picture, or what is see-through in a lossy one). The
/// decoder reads the first chunk of a kind, and only the first chunk of a WebP that is not extended.
pub fn fit(bytes: &[u8]) -> Result<&[u8], String> {
    let (width, height) = sniff(bytes).and_then(|s| s.size).ok_or(DAMAGED)?;
    if u64::from(width) * u64::from(height) > u64::from(MOST_PIXELS) {
        return Err(too_large());
    }
    let size = (width as usize, height as usize);
    let read = if extended(bytes) { usize::MAX } else { 1 };
    let first = |wanted: &[u8]| {
        let found = chunks(bytes).take(read).find(|(kind, _)| *kind == wanted);
        found.map(|(_, body)| body.unwrap_or_default())
    };
    // A frame starts with a signature and its size (5 bytes). What is see-through has one byte, whose two lowest bits say how it is packed.
    if let Some(frame) = first(b"VP8L") {
        tables(frame.get(5..).unwrap_or_default(), size)?;
    }
    if let Some((1, stream)) = first(b"ALPH").and_then(|b| Some((b.first()? & 3, b.get(1..)?))) {
        tables(stream, size)?;
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "frames_tests.rs"]
mod tests;
