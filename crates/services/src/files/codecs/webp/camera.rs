//! A WebP without what the camera wrote beside the picture (issue #1515). The head of the file says how long it is and which blocks it has, so it is
//! written again after the blocks.

use super::frames::{chunks, extended};
use crate::files::camera::{rewrite, turn, Fate};

/// The blocks a WebP is drawn from: the extended head, the colour profile, the frames, what is see-through and the parts of an animation.
const DRAWN: [&[u8]; 7] = [
    b"VP8X", b"ICCP", b"ALPH", b"VP8 ", b"VP8L", b"ANIM", b"ANMF",
];

/// The bit of the extended head that says that there is an EXIF block, and the bits that stay: all but this one and that of XMP (4).
const HAS_EXIF: u8 = 0b0000_1000;
const OTHERS: u8 = 0b1111_0011;

/// The block that `rest` starts with and what becomes of it: of EXIF the turn stays, and what the picture is not drawn from goes.
fn block(rest: &[u8]) -> Option<(usize, Fate)> {
    let (kind, after) = rest.split_at_checked(4)?;
    let (len, body) = after.split_first_chunk::<4>()?;
    let len = u32::from_le_bytes(*len) as usize;
    let fate = match kind {
        b"EXIF" => turn(&body[..len.min(body.len())]).map_or(Fate::Drop, |turn| {
            let len = (turn.len() as u32).to_le_bytes();
            Fate::Replace([kind, &len, &turn].concat())
        }),
        _ if DRAWN.contains(&kind) => Fate::Keep,
        _ => Fate::Drop,
    };
    // A body of an odd length has one more byte after it.
    Some((len.saturating_add(8 + len % 2), fate))
}

/// The WebP `bytes` without its camera data.
pub fn without(bytes: Vec<u8>) -> Vec<u8> {
    // The first twelve bytes are the name of the container, the length of what follows it and the name of the format.
    let mut out = rewrite(bytes, 12, block);
    let len = (out.len().saturating_sub(8) as u32).to_le_bytes();
    if let Some(said) = out.get_mut(4..8) {
        said.copy_from_slice(&len);
    }
    let turned = chunks(&out).any(|(kind, _)| kind == b"EXIF");
    if extended(&out) {
        if let Some(flags) = out.get_mut(20) {
            *flags &= OTHERS;
            *flags |= if turned { HAS_EXIF } else { 0 };
        }
    }
    out
}
