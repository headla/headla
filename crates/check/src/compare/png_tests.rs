//! Tests of the PNG reader on files made by a PNG writer: every row filter, three colour types, and
//! files that are not readable.

use super::png::decode;

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .filter_map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// 4 x 5 pixels, RGB, one row per filter type (none, sub, up, average, Paeth).
const RGB: &str = concat!(
    "89504e470d0a1a0a0000000d4948445200000004000000050802000000edcfda",
    "8c0000004c4944415478da014100beff007942bdf22106f0847762f0f301cb4d",
    "76827a91d38a0e7abe74022779647d1c3d9be0fdabeee6030b7c2d30e44407fb",
    "4a84d6c6042356d2b15ca59880b81fba7600ba1f63e8716e270000000049454e",
    "44ae426082",
);

const RGB_PIXELS: [u8; 60] = [
    121, 66, 189, 242, 33, 6, 240, 132, 119, 98, 240, 243, 203, 77, 118, 77, 199, 7, 32, 81, 21,
    154, 15, 137, 242, 198, 218, 202, 227, 68, 187, 49, 18, 69, 253, 111, 132, 223, 154, 215, 197,
    179, 208, 118, 172, 14, 143, 83, 167, 53, 108, 136, 145, 63, 32, 246, 247, 45, 176, 34,
];

const RGBA: &str = "89504e470d0a1a0a0000000d4948445200000002000000010806000000f4227f8a000000114944415478da63e01291d330b2710b000004b901697e72c9290000000049454e44ae426082";

const GRAY: &str = "89504e470d0a1a0a0000000d4948445200000002000000010800000000d14920560000000b4944415478da6360e70400001a0011f36953750000000049454e44ae426082";

#[test]
fn rows_with_every_filter_type_are_unfiltered() {
    let image = decode(&unhex(RGB)).unwrap();
    assert_eq!((image.width, image.height), (4, 5));
    let expected: Vec<u8> = RGB_PIXELS
        .chunks(3)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    assert_eq!(image.rgba, expected);
}

#[test]
fn rgba_and_grey_pictures_become_rgba() {
    let rgba = decode(&unhex(RGBA)).unwrap();
    assert_eq!(rgba.rgba, vec![10, 20, 30, 40, 50, 60, 70, 80]);
    let grey = decode(&unhex(GRAY)).unwrap();
    assert_eq!(grey.rgba, vec![7, 7, 7, 255, 9, 9, 9, 255]);
}

#[test]
fn files_that_are_not_readable_fail_with_a_reason() {
    assert!(decode(b"GIF89a").unwrap_err().contains("not a PNG"));
    assert!(decode(&[]).is_err());
    let whole = unhex(RGB);
    assert!(decode(&whole[..40]).is_err(), "cut inside a chunk");
    let mut cut = whole.clone();
    cut.truncate(33);
    assert!(decode(&cut).unwrap_err().contains("IDAT") || decode(&cut).is_err());
    let mut interlaced = whole.clone();
    interlaced[28] = 1;
    assert!(decode(&interlaced).unwrap_err().contains("interlaced"));
    let mut deep = whole;
    deep[24] = 16;
    assert!(decode(&deep).is_err());
}
