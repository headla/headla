//! The pictures the file tests and the self-test upload (issue #530: written once for both), and recorded JPEG and WebP pictures (issue #287).

use headla_core::files::png::{encode, Image};

pub mod geotagged;

/// A PNG picture of 8 by 4 pixels, red at the left and blue at the right.
pub fn striped() -> Vec<u8> {
    let rgba = (0..32u32)
        .flat_map(|i| [(255 - (i % 8) * 36) as u8, 40, ((i % 8) * 36) as u8, 255])
        .collect();
    encode(&Image {
        width: 8,
        height: 4,
        rgba,
    })
}

/// A JPEG of 640 by 400 pixels written by another program (Pillow with libjpeg, quality 85): the left half red
/// (220, 40, 40), the right half blue (40, 60, 220).
pub const HALVES_JPEG: &[u8] = include_bytes!("pictures/halves.jpg");

/// The same picture as a lossy WebP written by Pillow (libwebp, quality 85).
pub const HALVES_WEBP: &[u8] = include_bytes!("pictures/halves.webp");

/// A JPEG a phone could have made, written by Pillow: 40 by 64 pixels as stored, with the EXIF orientation "turn right" (6), so it is
/// shown 64 by 40 with the left half red and the right half blue (the colours above), and with an sRGB colour profile of 588 bytes.
pub const SIDEWAYS_JPEG: &[u8] = include_bytes!("pictures/sideways.jpg");

/// An animated WebP of 64 by 40 pixels written by Pillow: a red frame, then a blue one.
pub const MOVING_WEBP: &[u8] = include_bytes!("pictures/moving.webp");

/// The same animation as a PNG written by Pillow.
pub const MOVING_PNG: &[u8] = include_bytes!("pictures/moving.png");

/// A lossless WebP of 7300 by 7200 pixels (52.56 million) written by Pillow, the two halves in the colours above: just more pixels than the
/// server resizes (issue #1072), in a few kilobytes.
pub const LARGE_WEBP: &[u8] = include_bytes!("pictures/large.webp");

/// A gray JPEG of this size, with a colour for every second pixel both ways, as a phone writes its photos (issue #1072). Its two code tables hold one code of
/// one bit (0: no difference from the block before, or the end of the block), so its picture data is zeros and a photo of 50 million pixels
/// takes 300 KB and no encoder.
pub fn plain_jpeg(width: u16, height: u16) -> Vec<u8> {
    let segment = |kind: u8, body: &[u8]| {
        let len = (body.len() as u16 + 2).to_be_bytes();
        [&[0xFF, kind], &len[..], body].concat()
    };
    let ((w, h), one_code) = (
        (width.to_be_bytes(), height.to_be_bytes()),
        [&[1][..], &[0; 16]].concat(),
    );
    let frame = [
        8, h[0], h[1], w[0], w[1], 3, 1, 0x22, 0, 2, 0x11, 0, 3, 0x11, 0,
    ];
    let blocks = usize::from(width).div_ceil(16) * usize::from(height).div_ceil(16);
    [
        vec![0xFF, 0xD8],
        segment(0xDB, &[&[0][..], &[1; 64]].concat()),
        segment(0xC0, &frame),
        segment(0xC4, &[&[0x00][..], &one_code].concat()),
        segment(0xC4, &[&[0x10][..], &one_code].concat()),
        segment(0xDA, &[3, 1, 0, 2, 0, 3, 0, 0, 63, 0]),
        // Six parts of two bits in each block of 16 by 16 pixels.
        vec![0; (blocks * 12).div_ceil(8)],
        vec![0xFF, 0xD9],
    ]
    .concat()
}

/// Pictures packed without loss by Pillow (libwebp), each with where its lossless
/// stream starts and the bytes that the code tables of its lossless frame take in the decoder (issue
/// #1083), counted by a script of its own that follows the specification. Between them they use every transform but the plain one, a colour
/// cache, copies, two groups of tables and, in the last, a lossless frame with what is see-through in a lossy picture.
pub const LOSSLESS_WEBPS: [(&[u8], usize, usize); 5] = [
    (include_bytes!("pictures/blocks.webp"), 25, 7564),
    (include_bytes!("pictures/two-colours.webp"), 25, 1968),
    (include_bytes!("pictures/sixteen-colours.webp"), 25, 4436),
    (include_bytes!("pictures/seventeen-colours.webp"), 25, 2020),
    (include_bytes!("pictures/see-through.webp"), 39, 3068),
];

/// An extended WebP (`VP8X`, issue #287) whose header has these `flags` and says this size, followed by `chunks`: (kind, body). What the
/// chunks hold is not checked, so a test can put a frame of another size in it.
pub fn extended_webp(
    flags: u8,
    (width, height): (u32, u32),
    chunks: &[(&[u8; 4], &[u8])],
) -> Vec<u8> {
    let side = |n: u32| (n - 1).to_le_bytes();
    let (w, h) = (side(width), side(height));
    let head = [flags, 0, 0, 0, w[0], w[1], w[2], h[0], h[1], h[2]];
    let mut body = b"WEBP".to_vec();
    for (kind, part) in [(b"VP8X", &head[..])].iter().chain(chunks) {
        body.extend(*kind);
        body.extend((part.len() as u32).to_le_bytes());
        body.extend(*part);
        body.extend(vec![0; part.len() % 2]);
    }
    [b"RIFF", &(body.len() as u32).to_le_bytes()[..], &body].concat()
}
