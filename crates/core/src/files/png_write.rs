//! PNG pictures written in plain Rust (issue #3): RGB, or RGBA when a pixel is see-through, with rows that are not compressed (a thumbnail is
//! small, and a compressor would be a dependency). The rows go straight into the file, so a large picture is held twice at most: its pixels and
//! the file (issue #1191).

use super::png::{Image, SIGNATURE};

/// The most bytes a block of a zlib stream that is not compressed holds.
const BLOCK: usize = 65_535;

pub(super) fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in parts.iter().flat_map(|p| p.iter()) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Write one chunk: the length of its body, its kind, the body and their checksum.
pub fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    chunk_of(out, kind, body.len(), |out| out.extend(body));
}

/// A chunk whose body, of `len` bytes, is written straight into the file.
fn chunk_of(out: &mut Vec<u8>, kind: &[u8; 4], len: usize, body: impl FnOnce(&mut Vec<u8>)) {
    out.extend((len as u32).to_be_bytes());
    let from = out.len();
    out.extend(kind);
    body(out);
    let sum = crc32(&[&out[from..]]);
    out.extend(sum.to_be_bytes());
}

/// The length of the zlib stream of `len` bytes: its head, five bytes before each block, the bytes and their checksum.
fn stored_len(len: usize) -> usize {
    2 + 5 * len.div_ceil(BLOCK) + len + 4
}

/// A zlib stream whose blocks are not compressed, written as its bytes come.
struct Stored<'a> {
    out: &'a mut Vec<u8>,
    /// The bytes of the blocks that are not begun yet, and those still to come in this one.
    left: usize,
    room: usize,
    sums: (u32, u32),
}

impl Stored<'_> {
    /// The start of the stream of `len` bytes.
    fn new(out: &mut Vec<u8>, len: usize) -> Stored<'_> {
        out.extend([0x78, 0x01]);
        Stored {
            out,
            left: len,
            room: 0,
            sums: (1, 0),
        }
    }

    /// The head of the next block: is it the last one, its length, and the length with its bits turned.
    fn begin(&mut self) {
        self.room = self.left.min(BLOCK);
        self.left -= self.room;
        self.out.push(u8::from(self.left == 0));
        self.out.extend((self.room as u16).to_le_bytes());
        self.out.extend((!(self.room as u16)).to_le_bytes());
    }

    /// The next bytes; all together are as many as the stream was started with.
    fn put(&mut self, bytes: &[u8]) {
        for byte in bytes {
            if self.room == 0 {
                self.begin();
            }
            self.room -= 1;
            self.out.push(*byte);
            self.sums.0 = (self.sums.0 + u32::from(*byte)) % 65_521;
            self.sums.1 = (self.sums.1 + self.sums.0) % 65_521;
        }
    }

    fn end(self) {
        let (a, b) = self.sums;
        // Both are under 65,521, so each fits in two bytes.
        self.out.extend((b as u16).to_be_bytes());
        self.out.extend((a as u16).to_be_bytes());
    }
}

/// `raw` as a zlib stream whose blocks are not compressed.
pub(super) fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(stored_len(raw.len()));
    let mut stream = Stored::new(&mut out, raw.len());
    stream.put(raw);
    stream.end();
    out
}

/// Write a picture as a PNG: RGB, or RGBA when some pixel is not opaque.
pub fn encode(image: &Image) -> Vec<u8> {
    encode_in(image, None)
}

/// As [`encode`], with the colour profile the pixels are in.
pub fn encode_in(image: &Image, profile: Option<&[u8]>) -> Vec<u8> {
    let opaque = image.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let (color, per) = if opaque { (2u8, 3usize) } else { (6, 4) };
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(image.width.to_be_bytes());
    ihdr.extend(image.height.to_be_bytes());
    ihdr.extend([8, color, 0, 0, 0]);
    let mut out = SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    if let Some(p) = profile {
        // Its name, the end of the name, the way it is packed (0: zlib) and the packed profile.
        chunk(
            &mut out,
            b"iCCP",
            &[b"icc\0\0", &zlib_stored(p)[..]].concat(),
        );
    }
    let raw = image.height as usize * (image.width as usize * per + 1);
    let len = stored_len(raw);
    // Room for the rest of the file at once (a chunk has 12 bytes beside its body), so a large one is not copied as it grows.
    out.reserve_exact(len + 24);
    chunk_of(&mut out, b"IDAT", len, |out| {
        let mut stream = Stored::new(out, raw);
        for row in image.rgba.chunks_exact(image.width as usize * 4) {
            stream.put(&[0]);
            for px in row.as_chunks::<4>().0 {
                stream.put(&px[..per]);
            }
        }
        stream.end();
    });
    chunk(&mut out, b"IEND", &[]);
    out
}
