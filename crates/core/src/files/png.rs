//! PNG pictures read in plain Rust (issue #3), for the transforms of the `/assets` route; `png_write` writes them. A picture becomes 8-bit RGBA;
//! what is read: gray, gray with alpha, RGB, RGBA and palette pictures of 1 to 16 bits, not interlaced. A picture over [`MOST_PIXELS`] is refused.

use super::inflate::zlib;
use super::sniff::be32;

pub use super::png_write::{chunk, encode, encode_in};

/// The most pixels a PNG read may have (16 million: 64 MB as RGBA, and up to 128 MB as the file has them, when it has 16 bits). The other formats
/// have a limit of their own (`headla-services`, issue #1072).
pub const MOST_PIXELS: u64 = 16_000_000;

/// The bytes every PNG starts with.
pub(super) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A picture: its size and its pixels, four bytes (red, green, blue, alpha) each, row by row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the head chunk says.
struct Head {
    width: u32,
    height: u32,
    depth: u8,
    color: u8,
}

impl Head {
    fn channels(&self) -> usize {
        match self.color {
            0 | 3 => 1,
            4 => 2,
            2 => 3,
            _ => 4,
        }
    }

    /// Bytes of one row of the file, without its filter byte.
    fn row(&self) -> usize {
        (self.width as usize * self.channels() * usize::from(self.depth)).div_ceil(8)
    }

    /// Bytes from one pixel to the next in the filters (at least one).
    fn step(&self) -> usize {
        (self.channels() * usize::from(self.depth))
            .div_ceil(8)
            .max(1)
    }
}

fn head(chunk: &[u8]) -> Result<Head, &'static str> {
    let h = Head {
        width: be32(chunk, 0).ok_or("the picture has no head")?,
        height: be32(chunk, 4).ok_or("the picture has no head")?,
        depth: *chunk.get(8).ok_or("the picture has no head")?,
        color: *chunk.get(9).ok_or("the picture has no head")?,
    };
    let sound = matches!(
        (h.color, h.depth),
        (0, 1 | 2 | 4 | 8 | 16) | (2 | 4 | 6, 8 | 16) | (3, 1 | 2 | 4 | 8)
    );
    if !sound || chunk.get(10) != Some(&0) || chunk.get(11) != Some(&0) {
        return Err("this kind of PNG is not supported");
    }
    if chunk.get(12) != Some(&0) {
        return Err("a PNG that is interlaced is not supported");
    }
    if h.width == 0 || h.height == 0 || u64::from(h.width) * u64::from(h.height) > MOST_PIXELS {
        return Err("the picture is too large");
    }
    Ok(h)
}

/// The Paeth predictor of a PNG row filter: of the left, upper and upper-left bytes, the one nearest to left + up - upper-left.
pub fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i32::from(a), i32::from(b), i32::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Undo the row filters in place; the rows are `row + 1` bytes (a filter byte first).
fn unfilter(raw: &mut [u8], h: &Head) -> Result<(), &'static str> {
    let (row, step) = (h.row(), h.step());
    for y in 0..h.height as usize {
        let at = y * (row + 1);
        let kind = raw[at];
        for i in 0..row {
            let left = if i >= step { raw[at + 1 + i - step] } else { 0 };
            let (up, upleft) = if y == 0 {
                (0, 0)
            } else {
                let above = at - (row + 1) + 1;
                (
                    raw[above + i],
                    if i >= step { raw[above + i - step] } else { 0 },
                )
            };
            let add = match kind {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, upleft),
                _ => return Err("a row of the picture has a filter that does not exist"),
            };
            raw[at + 1 + i] = raw[at + 1 + i].wrapping_add(add);
        }
    }
    Ok(())
}

/// The value of sample `n` of a row (1, 2 or 4 bits are packed; 8 is a byte; 16 gives its high byte).
fn sample(row: &[u8], n: usize, depth: u8) -> u8 {
    match depth {
        8 => row[n],
        16 => row[2 * n],
        d => {
            let per = 8 / usize::from(d);
            let shift = 8 - usize::from(d) * (n % per + 1);
            (row[n / per] >> shift) & ((1u8 << d) - 1)
        }
    }
}

/// Spread a sample of fewer than 8 bits over the whole range (a gray of 2 bits: 0, 85, 170, 255).
fn widen(value: u8, depth: u8) -> u8 {
    if depth >= 8 {
        value
    } else {
        (u16::from(value) * 255 / ((1u16 << depth) - 1)) as u8
    }
}

fn to_rgba(raw: &[u8], h: &Head, palette: &[u8], alpha: &[u8]) -> Result<Vec<u8>, &'static str> {
    let (row, ch) = (h.row(), h.channels());
    let mut out = Vec::with_capacity(h.width as usize * h.height as usize * 4);
    for y in 0..h.height as usize {
        let line = &raw[y * (row + 1) + 1..(y + 1) * (row + 1)];
        for x in 0..h.width as usize {
            let s = |c: usize| sample(line, x * ch + c, h.depth);
            let px = match h.color {
                0 => {
                    let g = widen(s(0), h.depth);
                    [g, g, g, 255]
                }
                4 => [s(0), s(0), s(0), s(1)],
                2 => [s(0), s(1), s(2), 255],
                6 => [s(0), s(1), s(2), s(3)],
                _ => {
                    let i = usize::from(s(0));
                    let rgb = palette
                        .get(3 * i..3 * i + 3)
                        .ok_or("a pixel names a colour the palette does not have")?;
                    [rgb[0], rgb[1], rgb[2], alpha.get(i).copied().unwrap_or(255)]
                }
            };
            out.extend(px);
        }
    }
    Ok(out)
}

/// The chunks of a PNG in their order: (kind, body). The last one is an error when the bytes end inside it.
pub(super) fn chunks(bytes: &[u8]) -> impl Iterator<Item = Result<(&[u8], &[u8]), &'static str>> {
    let mut at = SIGNATURE.len();
    std::iter::from_fn(move || {
        let (len, kind) = (be32(bytes, at)? as usize, bytes.get(at + 4..at + 8)?);
        let body = bytes.get(at + 8..at + 8 + len);
        at += 12 + len;
        Some(body.map(|b| (kind, b)).ok_or("the picture is cut short"))
    })
}

/// Read a PNG picture.
pub fn decode(bytes: &[u8]) -> Result<Image, &'static str> {
    if !bytes.starts_with(SIGNATURE) {
        return Err("this is not a PNG picture");
    }
    let (mut found, mut data, mut palette, mut alpha) = (None, vec![], vec![], vec![]);
    for next in chunks(bytes) {
        let (kind, body) = next?;
        match kind {
            b"IHDR" => found = Some(head(body)?),
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => alpha = body.to_vec(),
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
    }
    let h = found.ok_or("the picture has no head")?;
    let size = (h.row() + 1) * h.height as usize;
    let mut raw = zlib(&data, size).ok_or("the picture's pixels are damaged")?;
    if raw.len() != size {
        return Err("the picture's pixels are not the size its head says");
    }
    unfilter(&mut raw, &h)?;
    let rgba = to_rgba(&raw, &h, &palette, if h.color == 3 { &alpha } else { &[] })?;
    Ok(Image {
        width: h.width,
        height: h.height,
        rgba,
    })
}

#[cfg(test)]
#[path = "png_tests.rs"]
mod tests;
