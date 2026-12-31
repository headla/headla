//! Tests of the PNG reader and writer: pictures made by another program (every row filter), packed palettes, the round trip, and what is refused.

use super::*;
use crate::files::png_write::{chunk, crc32, zlib_stored};
use crate::files::vectors::*;

fn expected_rgb() -> Vec<u8> {
    RGB_ROWS
        .iter()
        .flat_map(|r| r.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]))
        .collect()
}

#[test]
fn an_rgb_picture_with_every_row_filter_is_read() {
    let image = decode(&unhex(RGB_PNG)).unwrap();
    assert_eq!((image.width, image.height), (8, 6));
    assert_eq!(image.rgba, expected_rgb());
}

#[test]
fn an_rgba_picture_and_a_gray_picture_are_read() {
    let image = decode(&unhex(RGBA_PNG)).unwrap();
    let want: Vec<u8> = RGBA_ROWS.iter().flat_map(|r| r.iter().copied()).collect();
    assert_eq!(image.rgba, want);
    let gray = decode(&unhex(GRAY_PNG)).unwrap();
    let want: Vec<u8> = GRAY_ROWS
        .iter()
        .flat_map(|r| r.iter().flat_map(|g| [*g, *g, *g, 255]))
        .collect();
    assert_eq!(gray.rgba, want);
}

/// A PNG of the given head and pixels made here (stored blocks).
fn built(head: [u8; 13], extra: &[(&[u8; 4], Vec<u8>)], raw: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &head);
    for (kind, body) in extra {
        chunk(&mut out, kind, body);
    }
    chunk(&mut out, b"IDAT", &zlib_stored(raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn head_of(w: u32, h: u32, depth: u8, color: u8, interlace: u8) -> [u8; 13] {
    let mut b = [0u8; 13];
    b[..4].copy_from_slice(&w.to_be_bytes());
    b[4..8].copy_from_slice(&h.to_be_bytes());
    b[8] = depth;
    b[9] = color;
    b[12] = interlace;
    b
}

#[test]
fn a_palette_picture_of_two_bits_is_unpacked_with_its_see_through_colour() {
    let palette = vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30];
    let png = built(
        head_of(4, 2, 2, 3, 0),
        &[(b"PLTE", palette), (b"tRNS", vec![128])],
        &[0, 0b0001_1011, 0, 0b1110_0100],
    );
    let image = decode(&png).unwrap();
    let want = [
        [255, 0, 0, 128],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [10, 20, 30, 255],
        [10, 20, 30, 255],
        [0, 0, 255, 255],
        [0, 255, 0, 255],
        [255, 0, 0, 128],
    ];
    assert_eq!(image.rgba, want.concat());
}

#[test]
fn a_gray_picture_of_one_bit_is_black_and_white_and_one_of_sixteen_bits_gives_its_high_byte() {
    let one = decode(&built(head_of(8, 1, 1, 0, 0), &[], &[0, 0b1010_0101])).unwrap();
    let grays: Vec<u8> = one.rgba.chunks(4).map(|p| p[0]).collect();
    assert_eq!(grays, [255, 0, 255, 0, 0, 255, 0, 255]);
    let sixteen = decode(&built(
        head_of(2, 1, 16, 0, 0),
        &[],
        &[0, 0x12, 0x34, 0xAB, 0xCD],
    ))
    .unwrap();
    assert_eq!(sixteen.rgba, [0x12, 0x12, 0x12, 255, 0xAB, 0xAB, 0xAB, 255]);
}

#[test]
fn what_is_written_is_read_back_and_an_opaque_picture_is_written_without_alpha() {
    let opaque = Image {
        width: 3,
        height: 2,
        rgba: (0..6u8).flat_map(|i| [i * 40, 255 - i, 7, 255]).collect(),
    };
    let png = encode(&opaque);
    assert_eq!(png[25], 2, "colour type 2: RGB");
    assert_eq!(decode(&png).unwrap(), opaque);
    let see_through = Image {
        width: 2,
        height: 1,
        rgba: vec![1, 2, 3, 4, 5, 6, 7, 255],
    };
    let png = encode(&see_through);
    assert_eq!(png[25], 6, "colour type 6: RGBA");
    assert_eq!(decode(&png).unwrap(), see_through);
}

#[test]
fn a_large_picture_is_written_in_several_stored_blocks_and_read_back() {
    let (w, h) = (300u32, 300u32);
    let rgba: Vec<u8> = (0..w * h)
        .flat_map(|i| [(i % 251) as u8, (i % 13) as u8, (i / 300) as u8, 255])
        .collect();
    let image = Image {
        width: w,
        height: h,
        rgba,
    };
    let png = encode(&image);
    assert_eq!(decode(&png).unwrap(), image);
    // Its room is taken once, so a large file is not copied as it grows (issue #1191).
    assert_eq!(png.capacity(), png.len());
}

#[test]
fn the_checksum_of_the_chunks_is_the_one_of_the_standard() {
    // The CRC-32 of "IEND" is the well-known last four bytes of every PNG.
    assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    // The Adler-32 at the end of a zlib stream: the known one of a short text, and one that zlib gave for bytes that fill more than a block.
    for (raw, sum) in [
        (b"Wikipedia".to_vec(), [0x11, 0xE6, 0x03, 0x98]),
        (vec![0xFF; 70_000], [0x2A, 0x28, 0x6E, 0x81]),
    ] {
        assert!(zlib_stored(&raw).ends_with(&sum), "{} bytes", raw.len());
    }
    let png = encode(&Image {
        width: 1,
        height: 1,
        rgba: vec![0, 0, 0, 255],
    });
    assert_eq!(&png[png.len() - 4..], [0xAE, 0x42, 0x60, 0x82]);
}

#[test]
fn what_cannot_be_read_is_refused_with_a_reason() {
    assert_eq!(
        decode(b"not a png").unwrap_err(),
        "this is not a PNG picture"
    );
    assert!(decode(&built(head_of(2, 2, 8, 2, 1), &[], &[0; 14]))
        .unwrap_err()
        .contains("interlaced"));
    assert!(decode(&built(head_of(2, 2, 7, 2, 0), &[], &[0; 14]))
        .unwrap_err()
        .contains("not supported"));
    assert!(decode(&built(head_of(5000, 5000, 8, 2, 0), &[], &[0; 4]))
        .unwrap_err()
        .contains("too large"));
    assert!(decode(&built(head_of(0, 5, 8, 2, 0), &[], &[0; 4])).is_err());
    assert!(decode(&built(head_of(2, 2, 8, 2, 0), &[], &[0; 5])).is_err());
    assert!(decode(&built(head_of(1, 1, 8, 2, 0), &[], &[9, 1, 2, 3]))
        .unwrap_err()
        .contains("filter"));
    assert!(decode(&built(
        head_of(1, 1, 8, 3, 0),
        &[(b"PLTE", vec![0, 0, 0])],
        &[0, 5]
    ))
    .unwrap_err()
    .contains("palette"));
    let good = unhex(RGB_PNG);
    assert!(decode(&good[..good.len() - 40]).is_err());
}

#[test]
fn damaged_pictures_never_panic() {
    let good = unhex(RGBA_PNG);
    for cut in 0..good.len() {
        let _ = decode(&good[..cut]);
    }
    for at in 0..good.len() {
        let mut bent = good.clone();
        bent[at] ^= 0xA5;
        let _ = decode(&bent);
    }
}
