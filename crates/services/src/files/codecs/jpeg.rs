//! `format=jpeg`: read and written by the `image` crate. A JPEG has no see-through pixels, so they are drawn on white; `quality` (1 to 100,
//! default [`DEFAULT_QUALITY`]) sets how much detail is kept.

use super::{profile_with, read_with, write_with, Image};
use crate::files::camera::{rewrite, turn, Fate};
use headla_core::files::format::DEFAULT_QUALITY;
use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageFormat};

headla_core::registry_entry! {
    /// The format.
    Jpeg: "jpeg", order 20
}

/// The pixels without alpha, a see-through pixel drawn on white.
fn on_white(img: &Image) -> Vec<u8> {
    let (pixels, _) = img.rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let a = u32::from(a);
            let mix = move |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
            [mix(r), mix(g), mix(b)]
        })
        .collect()
}

/// How far the picture data of a scan go: to the first marker of a block. In the data themselves a byte FF is followed by a zero, by a mark to
/// start again (D0 to D7), or by more bytes FF.
fn scan(data: &[u8]) -> usize {
    let mut mark = None;
    for (at, byte) in data.iter().enumerate() {
        match (byte, mark) {
            (0xFF, None) => mark = Some(at),
            (0xFF, Some(_)) => {}
            (0xC0..=0xCF | 0xD8..=0xFE, Some(start)) => return start,
            _ => mark = None,
        }
    }
    data.len()
}

/// The block that `rest` starts with, up to the next one, and what becomes of it (issue #1515). Kept are the tables, the frame and the scans of the
/// picture, its colours (the JFIF block without its preview, the profile and the note of Adobe on how they are mixed) and, of EXIF, the turn of the
/// photo.
fn block(rest: &[u8]) -> Option<(usize, Fate)> {
    let start = rest.iter().position(|b| *b == 0xFF)?;
    if start > 0 {
        // Stray bytes, which decoders skip.
        return Some((start, Fate::Drop));
    }
    // Any number of bytes FF may stand before the marker.
    let at = rest.iter().position(|b| *b != 0xFF)?;
    let marker = rest[at];
    match marker {
        0xD9 => return Some((at + 1, Fate::Last)),
        // Markers without a body, which say nothing outside a scan. The byte that is left of one is a stray byte.
        0x00 | 0x01 | 0xD0..=0xD8 => return Some((at, Fate::Drop)),
        _ => {}
    }
    let (len, after) = rest[at + 1..].split_first_chunk::<2>()?;
    // The length counts its own two bytes. One that does not is damage no decoder reads past.
    let len = usize::from(u16::from_be_bytes(*len)).checked_sub(2)?;
    let (body, data) = after.split_at(len.min(after.len()));
    let end = at + 3 + body.len();
    let fate = match marker {
        0xDA => return Some((end + scan(data), Fate::Keep)),
        0xC0..=0xDF => Fate::Keep,
        0xE0 if body.starts_with(b"JFIF\0") => without_preview(marker, body),
        0xE2 if body.starts_with(b"ICC_PROFILE\0") => Fate::Keep,
        0xEE if body.starts_with(b"Adobe") => Fate::Keep,
        0xE1 if body.starts_with(EXIF) => {
            turn(body).map_or(Fate::Drop, |turn| replaced(marker, EXIF, &turn))
        }
        _ => Fate::Drop,
    };
    Some((end, fate))
}

/// The block of `marker` with the body `start` and `rest` in the place of the one that is there.
fn replaced(marker: u8, start: &[u8], rest: &[u8]) -> Fate {
    // The length counts its own two bytes.
    let len = (2 + start.len() + rest.len()) as u16;
    Fate::Replace([&[0xFF, marker], &len.to_be_bytes()[..], start, rest].concat())
}

/// The JFIF block of `body`: its name, its version and the density of the picture (12 bytes) stay. The width and the height of a preview follow, then
/// its pixels, which may show the photo as it was before a crop or an edit (issue #1912): the block says then that it has none.
/// A block that ends before the size has no room for one, so `rewrite` keeps it as it is.
fn without_preview(marker: u8, body: &[u8]) -> Fate {
    match body.split_at_checked(12) {
        Some((fixed, preview)) if preview != [0, 0] => {
            replaced(marker, fixed, &[0, 0])
        }
        _ => Fate::Keep,
    }
}

/// The name of the EXIF block.
const EXIF: &[u8] = b"Exif\0\0";

impl super::PictureCodec for Jpeg {
    fn media_type(&self) -> &'static str {
        "image/jpeg"
    }

    fn decode(&self, bytes: &[u8]) -> Result<Image, String> {
        read_with(bytes, ImageFormat::Jpeg)
    }

    fn quality(&self, asked: Option<u8>) -> Option<u8> {
        Some(asked.unwrap_or(DEFAULT_QUALITY))
    }

    /// A photo takes about 0.1 bytes a pixel at quality 10, 0.3 at 80 and 0.9 at 100: the curve through what seven photos took.
    fn likely(&self, pixels: u64, quality: Option<u8>) -> u64 {
        let quality = quality.unwrap_or(DEFAULT_QUALITY).min(100);
        pixels * 9 / (110 - u64::from(quality))
    }

    fn profile(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        profile_with(bytes, ImageFormat::Jpeg)
    }

    fn without_camera_data(&self, bytes: Vec<u8>) -> Vec<u8> {
        // Two bytes say that it is a JPEG.
        rewrite(bytes, 2, block)
    }

    fn encode(
        &self,
        img: &Image,
        profile: Option<&[u8]>,
        quality: Option<u8>,
    ) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let q = quality.unwrap_or(DEFAULT_QUALITY).clamp(1, 100);
        let encoder = JpegEncoder::new_with_quality(&mut out, q);
        let (pixels, size) = (on_white(img), (img.width, img.height));
        write_with(encoder, &pixels, size, ExtendedColorType::Rgb8, profile)?;
        Ok(out)
    }
}
