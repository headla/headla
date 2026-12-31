//! What a file is, read from its first bytes and not from what the sender says it is (issue #3): the type (PNG, JPEG, GIF, WebP, the
//! video and audio of `media`, PDF, ZIP, text) and, for an image, its size in pixels. A file that claims to be a picture and is not one
//! is not stored as a picture, so the type that is kept, and later served, is the one the bytes have.

/// A check of one format: what the bytes are, when they start a file of that format.
pub(crate) type Check = fn(&[u8]) -> Option<Sniffed>;

/// What the bytes of a file are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sniffed {
    /// The media type: `image/png`, `application/pdf`, `text/plain`, …
    pub content_type: &'static str,
    /// The size in pixels of an image.
    pub size: Option<(u32, u32)>,
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}

/// The big-endian 32-bit number at `at`, when the bytes are there (the PNG reader uses it too).
pub(crate) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        *b.get(at + 3)?,
    ]))
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}

fn le24(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        0,
    ]))
}

fn image(content_type: &'static str, size: Option<(u32, u32)>) -> Option<Sniffed> {
    // A picture of no size, or of a size no browser draws, is not one.
    let sound = size.is_some_and(|(w, h)| (1..=65_535).contains(&w) && (1..=65_535).contains(&h));
    sound.then_some(Sniffed { content_type, size })
}

fn png(b: &[u8]) -> Option<Sniffed> {
    let head = b.get(..8)? == b"\x89PNG\r\n\x1a\n" && b.get(12..16)? == b"IHDR";
    head.then_some(())?;
    image("image/png", Some((be32(b, 16)?, be32(b, 20)?)))
}

fn gif(b: &[u8]) -> Option<Sniffed> {
    matches!(b.get(..6)?, b"GIF87a" | b"GIF89a").then_some(())?;
    image("image/gif", Some((le16(b, 6)?, le16(b, 8)?)))
}

/// What a walk over the segments of a JPEG found (issue #289).
enum Scan {
    /// The "start of frame" segment, and what it says (None for a size no browser draws).
    Frame(Option<Sniffed>),
    /// The bytes end inside a segment, or where the next one starts: the rest of the file may hold the frame.
    Cut,
    /// Not a JPEG: another start, or something no JPEG has before its frame.
    Not,
}

/// One step of the walk: the segment at `at` and where the next one starts.
fn segment(b: &[u8], at: usize) -> Result<usize, Scan> {
    match (b.get(at), b.get(at + 1)) {
        (None, _) | (Some(0xFF), None) => return Err(Scan::Cut),
        (Some(0xFF), Some(_)) => {}
        // Stray bytes before a marker, which decoders skip (#964). Stray bytes that run to the end of what was read are a broken file,
        // never a reason to read more: the read stays within its fixed limit.
        _ => return stray(b, at),
    }
    match b[at + 1] {
        // A fill byte, or a marker with no length.
        0xFF => Ok(at + 1),
        0xD8 | 0x01 | 0xD0..=0xD7 => Ok(at + 2),
        // The end of the picture, its data or a byte no marker has, before any frame.
        0xD9 | 0xDA | 0x00 => Err(Scan::Not),
        m @ 0xC0..=0xCF if !matches!(m, 0xC4 | 0xC8 | 0xCC) => {
            match (be16(b, at + 7), be16(b, at + 5)) {
                (Some(w), Some(h)) => Err(Scan::Frame(image("image/jpeg", Some((w, h))))),
                _ => Err(Scan::Cut),
            }
        }
        _ => match be16(b, at + 2).and_then(|n| usize::try_from(n).ok()) {
            None => Err(Scan::Cut),
            Some(n) if n < 2 => Err(Scan::Not),
            Some(n) => Ok(at + 2 + n),
        },
    }
}

/// Where the next marker starts after stray bytes at `at`, or `Not` when no marker follows them.
fn stray(b: &[u8], at: usize) -> Result<usize, Scan> {
    let rest = b.get(at..).unwrap_or_default();
    rest.iter()
        .position(|&c| c == 0xFF)
        .map(|n| at + n)
        .ok_or(Scan::Not)
}

/// Walk the segments of a JPEG to the first "start of frame", which says its size. Each step moves on, so the walk ends.
fn scan_jpeg(b: &[u8]) -> Scan {
    if !b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Scan::Not;
    }
    let mut at = 2;
    loop {
        match segment(b, at) {
            Ok(next) => at = next,
            Err(found) => return found,
        }
    }
}

/// The size of a JPEG: the first "start of frame" segment says it.
fn jpeg(b: &[u8]) -> Option<Sniffed> {
    match scan_jpeg(b) {
        Scan::Frame(found) => found,
        Scan::Cut | Scan::Not => None,
    }
}

/// Do these first bytes of a file start a JPEG that is cut off inside or right after a segment before its frame (its metadata is longer than
/// they are), so more must be read? A broken JPEG never asks for more. Nor does one whose bytes end inside a run of stray bytes before a
/// marker (#1005): stray bytes up to the end look like a broken file, so a real JPEG cut there by the read limit is not recognised and is sent
/// as `application/octet-stream`. The fixed read limit makes that acceptable: it only happens to a picture whose metadata runs past it.
pub fn jpeg_needs_more(bytes: &[u8]) -> bool {
    matches!(scan_jpeg(bytes), Scan::Cut)
}

/// The size of a frame of a WebP: what the chunk of this kind (`VP8 ` or `VP8L`) says at the start of its body. The server checks the frames
/// inside an extended WebP with it (issue #287).
pub fn webp_frame(kind: &[u8], body: &[u8]) -> Option<(u32, u32)> {
    match kind {
        b"VP8 " if body.get(3..6)? == [0x9D, 0x01, 0x2A] => {
            Some((le16(body, 6)? & 0x3FFF, le16(body, 8)? & 0x3FFF))
        }
        b"VP8L" if *body.first()? == 0x2F => {
            let bits =
                u32::from_le_bytes([*body.get(1)?, *body.get(2)?, *body.get(3)?, *body.get(4)?]);
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        _ => None,
    }
}

fn webp(b: &[u8]) -> Option<Sniffed> {
    (b.get(..4)? == b"RIFF" && b.get(8..12)? == b"WEBP").then_some(())?;
    let size = match b.get(12..16)? {
        b"VP8X" => (le24(b, 24)? + 1, le24(b, 27)? + 1),
        kind => webp_frame(kind, b.get(20..)?)?,
    };
    image("image/webp", Some(size))
}

/// Is this text a person could read: UTF-8, no control characters but the usual white space?
fn is_text(b: &[u8]) -> bool {
    let head = &b[..b.len().min(8192)];
    // A cut at the end of the sample may split a character: look at what is whole.
    let text = match std::str::from_utf8(head) {
        Ok(t) => t,
        Err(e) if e.error_len().is_none() => {
            std::str::from_utf8(&head[..e.valid_up_to()]).unwrap_or("")
        }
        Err(_) => return false,
    };
    !text.is_empty()
        && text
            .chars()
            .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

/// What the bytes are, or None for a file of a kind Headla does not know.
pub fn sniff(bytes: &[u8]) -> Option<Sniffed> {
    let pictures: [Check; 4] = [png, gif, jpeg, webp];
    let found = pictures
        .iter()
        .chain(&super::media::FORMATS)
        .find_map(|check| check(bytes));
    if found.is_some() {
        return found;
    }
    let plain = |content_type| Sniffed {
        content_type,
        size: None,
    };
    if bytes.starts_with(b"%PDF-") {
        Some(plain("application/pdf"))
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some(plain("application/zip"))
    } else if is_text(bytes) {
        Some(plain("text/plain"))
    } else {
        None
    }
}

#[cfg(test)]
#[path = "sniff_tests.rs"]
mod tests;
