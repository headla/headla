//! Read a PNG file into RGBA pixels (8 bits per channel, not interlaced: what a browser screenshot
//! is). The checksums of the chunks are not checked; the zlib reader fails on a damaged stream.

use super::inflate::zlib_decode;
use headla::libs::core::files::png::paeth;

/// The most pixels a picture may have (a 16000 x 16000 page is more than any screenshot).
const MAX_PIXELS: usize = 100_000_000;

/// A decoded picture: `rgba` holds four bytes per pixel, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

struct Header {
    width: usize,
    height: usize,
    channels: usize,
    color: u8,
}

fn be32(b: &[u8]) -> usize {
    b.iter().take(4).fold(0, |n, &x| (n << 8) | usize::from(x))
}

fn header(data: &[u8]) -> Result<Header, String> {
    if data.len() < 13 {
        return Err("the PNG header is short".into());
    }
    let (width, height) = (be32(&data[0..4]), be32(&data[4..8]));
    let (depth, color, interlace) = (data[8], data[9], data[12]);
    let channels = match color {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(format!("colour type {color} is not supported")),
    };
    if depth != 8 || interlace != 0 {
        return Err("only 8-bit pictures that are not interlaced are supported".into());
    }
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return Err(format!("a picture of {width} x {height} pixels"));
    }
    Ok(Header {
        width,
        height,
        channels,
        color,
    })
}

/// A chunk: its type and its data.
type Chunk<'a> = (&'a [u8], &'a [u8]);

/// The chunks of a PNG file, up to the end of the data.
fn chunks(file: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    if file.get(..8) != Some(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Err("not a PNG file".into());
    }
    let (mut at, mut out) = (8, vec![]);
    while at + 12 <= file.len() {
        let len = be32(&file[at..]);
        let data = file.get(at + 8..at + 8 + len).ok_or("a chunk ends early")?;
        out.push((&file[at + 4..at + 8], data));
        at += 12 + len;
    }
    Ok(out)
}

/// Undo the per-row filters in place; returns the rows without their filter byte.
fn unfilter(raw: &[u8], h: &Header) -> Result<Vec<u8>, String> {
    let stride = h.width * h.channels;
    if raw.len() != (stride + 1) * h.height {
        return Err("the pixel data has the wrong size".into());
    }
    let mut out = vec![0u8; stride * h.height];
    for y in 0..h.height {
        let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let left = if x >= h.channels {
                out[y * stride + x - h.channels]
            } else {
                0
            };
            let up = if y > 0 { out[(y - 1) * stride + x] } else { 0 };
            let corner = if y > 0 && x >= h.channels {
                out[(y - 1) * stride + x - h.channels]
            } else {
                0
            };
            let add = match line[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                other => return Err(format!("filter type {other}")),
            };
            out[y * stride + x] = line[x + 1].wrapping_add(add);
        }
    }
    Ok(out)
}

/// The picture in a PNG file.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    let all = chunks(file)?;
    let head = all
        .iter()
        .find(|(t, _)| *t == b"IHDR")
        .ok_or("no IHDR chunk")?;
    let h = header(head.1)?;
    let packed: Vec<u8> = all
        .iter()
        .filter(|(t, _)| *t == b"IDAT")
        .flat_map(|(_, d)| d.iter().copied())
        .collect();
    let raw = zlib_decode(&packed, (h.width * h.channels + 1) * h.height)?;
    let pixels = unfilter(&raw, &h)?;
    let mut rgba = Vec::with_capacity(h.width * h.height * 4);
    for px in pixels.chunks(h.channels) {
        match h.color {
            0 => rgba.extend([px[0], px[0], px[0], 255]),
            4 => rgba.extend([px[0], px[0], px[0], px[1]]),
            2 => rgba.extend([px[0], px[1], px[2], 255]),
            _ => rgba.extend_from_slice(px),
        }
    }
    Ok(Image {
        width: h.width,
        height: h.height,
        rgba,
    })
}
