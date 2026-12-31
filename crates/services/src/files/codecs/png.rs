//! `format=png`: read and written by Headla's own code (`headla_core::files::png`), which refuses a picture over 16 million pixels too.

use super::Image;
use crate::files::camera::{rewrite, turn, Fate};
use headla_core::files::png::{chunk, decode, encode_in};
use headla_core::files::profile::{of_png, png_moves};

headla_core::registry_entry! {
    /// The format.
    Png: "png", order 10
}

/// The blocks a PNG can be drawn without that say how it is drawn: what is see-through, the colours, the background, the size of a pixel and the
/// frames of an animation. A block it cannot be drawn without has a name that starts with a capital letter.
const DRAWN: [&[u8]; 16] = [
    b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"bKGD",
    b"hIST", b"pHYs", b"sPLT", b"acTL", b"fcTL", b"fdAT",
];

/// The block that `rest` starts with and what becomes of it (issue #1515): texts, times and blocks nobody knows go, and of EXIF the turn stays.
fn block(rest: &[u8]) -> Option<(usize, Fate)> {
    let (len, after) = rest.split_first_chunk::<4>()?;
    let (kind, body) = after.split_at_checked(4)?;
    // Beside its body a block has its length, its name and its checksum.
    let len = u32::from_be_bytes(*len) as usize;
    let fate = match kind {
        b"IEND" => Fate::Last,
        b"eXIf" => turn(&body[..len.min(body.len())]).map_or(Fate::Drop, |turn| {
            let mut new = Vec::new();
            chunk(&mut new, b"eXIf", &turn);
            Fate::Replace(new)
        }),
        _ if kind[0].is_ascii_uppercase() || DRAWN.contains(&kind) => Fate::Keep,
        _ => Fate::Drop,
    };
    Some((len.saturating_add(12), fate))
}

impl super::PictureCodec for Png {
    fn media_type(&self) -> &'static str {
        "image/png"
    }

    fn decode(&self, bytes: &[u8]) -> Result<Image, String> {
        decode(bytes).map_err(String::from)
    }

    /// Its pixels are not packed: three bytes each, four when some are see-through.
    fn likely(&self, pixels: u64, _quality: Option<u8>) -> u64 {
        pixels * 3
    }

    fn moves(&self, head: &[u8]) -> bool {
        png_moves(head)
    }

    fn profile(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        of_png(bytes)
    }

    fn without_camera_data(&self, bytes: Vec<u8>) -> Vec<u8> {
        // Eight bytes say that it is a PNG.
        rewrite(bytes, 8, block)
    }

    fn encode(
        &self,
        img: &Image,
        profile: Option<&[u8]>,
        _quality: Option<u8>,
    ) -> Result<Vec<u8>, String> {
        Ok(encode_in(img, profile))
    }
}
