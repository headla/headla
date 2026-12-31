//! Video and audio read from their first bytes (issue #964): MP4, M4V and MOV, WebM, Ogg, MP3 and WAV. Each format has its own check of the
//! bytes that start it, and each check needs bytes that text never has (a zero, a control character or a byte that is not UTF-8), so a text
//! file that starts with the same letters stays text. A browser plays these types in the page and seeks in them with `Range` requests.

use super::sniff::{be32, Check, Sniffed};

/// The types a browser plays in the page: a file of one of them is served inline. Every type the checks below find is here.
pub const PLAYED: [&str; 8] = [
    "video/mp4",
    "video/x-m4v",
    "video/quicktime",
    "video/webm",
    "video/ogg",
    "audio/ogg",
    "audio/mpeg",
    "audio/wav",
];

/// The checks, one per format, in the order they are tried.
pub(crate) const FORMATS: [Check; 5] = [iso, webm, ogg, mp3, wav];

fn media(content_type: &'static str) -> Sniffed {
    Sniffed {
        content_type,
        size: None,
    }
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// MP4, M4V and MOV: an `ftyp` box first, of a small length that is a whole number of 4-byte brands, and a brand of video. Pictures (AVIF,
/// HEIF), M4A sound and 3GP start with an `ftyp` box too, and a browser cannot show them as `video/mp4`: their brands, and every brand not
/// known here, stay unknown (#1005).
fn iso(b: &[u8]) -> Option<Sniffed> {
    let length = be32(b, 0)?;
    let sound = b.get(4..8)? == b"ftyp" && (16..=1024).contains(&length) && length % 4 == 0;
    sound.then_some(())?;
    match b.get(8..12)? {
        b"qt  " => Some(media("video/quicktime")),
        b"M4V " | b"M4VH" | b"M4VP" => Some(media("video/x-m4v")),
        b"isom" | b"iso2" | b"iso4" | b"iso5" | b"iso6" | b"mp41" | b"mp42" | b"avc1" | b"dash"
        | b"mmp4" | b"MSNV" => Some(media("video/mp4")),
        _ => None,
    }
}

/// WebM: an EBML header whose document type, in its first bytes, is `webm`.
fn webm(b: &[u8]) -> Option<Sniffed> {
    b.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]).then_some(())?;
    let head = b.get(4..b.len().min(64))?;
    let doc_type = [0x42, 0x82, 0x84, b'w', b'e', b'b', b'm'];
    head.windows(doc_type.len())
        .any(|w| w == doc_type)
        .then(|| media("video/webm"))
}

/// Ogg: the first page of a stream (version 0, "beginning of stream"); a Theora stream is video, any other is sound.
fn ogg(b: &[u8]) -> Option<Sniffed> {
    (b.get(..6)? == b"OggS\0\x02").then_some(())?;
    let codec = 27 + usize::from(*b.get(26)?);
    Some(match b.get(codec..codec + 7) {
        Some(b"\x80theora") => media("video/ogg"),
        _ => media("audio/ogg"),
    })
}

/// Bit rates of layer III in kbit/s by bit-rate index: MPEG-1, then MPEG-2 and 2.5. Index 0 ("free") has no frame length to check.
const KBITS: [[usize; 15]; 2] = [
    [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// The MPEG layer III frame header at `at`: the length of its frame in bytes, and what the next header of the same stream repeats (the
/// version and layer byte without its checksum bit, and the sample-rate index).
fn frame(b: &[u8], at: usize) -> Option<(usize, (u8, u8))> {
    let (sync, rates) = (*b.get(at + 1)?, *b.get(at + 2)?);
    let header = *b.get(at)? == 0xFF && sync & 0xE0 == 0xE0 && (sync >> 1) & 3 == 1;
    header.then_some(())?;
    // Samples per frame / 8 and the sample rates in Hz of each MPEG version; version 1 is reserved.
    let (per, rates_hz, kbits) = match (sync >> 3) & 3 {
        3 => (144_000, [44_100, 48_000, 32_000], &KBITS[0]),
        2 => (72_000, [22_050, 24_000, 16_000], &KBITS[1]),
        0 => (72_000, [11_025, 12_000, 8_000], &KBITS[1]),
        _ => return None,
    };
    let rate = (rates >> 2) & 3;
    let hz = *rates_hz.get(usize::from(rate))?;
    let kbits = *kbits.get(usize::from(rates >> 4)).filter(|k| **k > 0)?;
    let padding = usize::from((rates >> 1) & 1);
    Some((per * kbits / hz + padding, (sync & 0xFE, rate)))
}

/// MP3: an ID3 tag (version 2 to 4, a size in 7-bit bytes), or an MPEG layer III frame followed, where it ends, by the header of the next
/// frame of the same stream. One header has only three bytes of structure, which many binary files start with (#1005).
fn mp3(b: &[u8]) -> Option<Sniffed> {
    let tag = b.get(..3)? == b"ID3"
        && (2..=4).contains(b.get(3)?)
        && *b.get(4)? != 0xFF
        && b.get(6..10)?.iter().all(|c| *c < 0x80);
    let stream = || -> Option<bool> {
        let (length, first) = frame(b, 0)?;
        let (_, next) = frame(b, length)?;
        Some(first == next)
    };
    (tag || stream() == Some(true)).then(|| media("audio/mpeg"))
}

/// WAV: a RIFF file of the WAVE form whose first chunk is a `fmt ` chunk of a length the format has (16 to 40 bytes).
fn wav(b: &[u8]) -> Option<Sniffed> {
    let sound =
        b.get(..4)? == b"RIFF" && b.get(8..16)? == b"WAVEfmt " && (16..=40).contains(&le32(b, 16)?);
    sound.then(|| media("audio/wav"))
}

/// Does a browser play this type in the page?
pub fn plays(content_type: &str) -> bool {
    PLAYED.contains(&content_type)
}

#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
