//! Tests of the zlib reader: stored, fixed and dynamic blocks, and damaged streams.

use super::inflate::zlib_decode;

fn unhex(text: &str) -> Vec<u8> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    (0..clean.len() / 2)
        .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// `zlib.compress(b"hello hello hello hello", 9)`: one fixed-Huffman block with a back reference.
const FIXED: &str = "78dacb48cdc9c957c8402701680308b1";

/// 120 words from a list of eight, compressed at level 9: one dynamic-Huffman block.
const DYNAMIC: &str = concat!(
    "78da6d925d0e84200c84afc2d5306bd64d70d7647deae98d4cb55f890f94d29f",
    "99a160f35ecbbbae6b2da757dbb6d4329d6e3716c1d7dc72c1b5fa41d93b8e32",
    "f63da339fdf6ffb4dfb78420a1791821f5dacd3d8db0fb72e9e8453aca1a3155",
    "2d645ec0d3e870444f046b88b570831e63b06ca809708919f7ca098e0a2f04bd",
    "9896a21c4f1ea9c77c8179bc4c6e7bd411af03017249c6c717fef0057cc7f738",
    "00b435f5d7"
);

const DYNAMIC_TEXT: &str = concat!(
    "zeta gamma eta alpha beta beta zeta alpha ",
    "delta alpha beta eta eta beta delta beta ",
    "eta alpha beta delta alpha eta alpha delta ",
    "alpha gamma epsilon eta gamma beta epsilon gamma ",
    "beta delta zeta beta beta alpha delta theta ",
    "eta zeta theta theta zeta epsilon delta gamma ",
    "delta beta epsilon theta zeta theta epsilon beta ",
    "beta eta gamma zeta gamma theta eta alpha ",
    "beta zeta zeta zeta theta theta beta beta ",
    "epsilon theta beta alpha epsilon theta epsilon eta ",
    "zeta alpha theta zeta gamma beta theta alpha ",
    "delta epsilon gamma delta eta eta theta beta ",
    "gamma theta eta epsilon gamma eta epsilon eta ",
    "zeta eta delta gamma beta gamma gamma delta ",
    "delta alpha theta gamma epsilon epsilon alpha gamma",
);

#[test]
fn a_fixed_block_with_a_copy_is_read() {
    let out = zlib_decode(&unhex(FIXED), 1 << 20);
    assert_eq!(out, Ok(b"hello hello hello hello".to_vec()));
}

#[test]
fn a_dynamic_block_is_read() {
    let out = zlib_decode(&unhex(DYNAMIC), 1 << 20);
    assert_eq!(out, Ok(DYNAMIC_TEXT.as_bytes().to_vec()));
}

#[test]
fn a_stored_block_is_read() {
    let mut data = vec![0x78, 0x01, 0x01, 5, 0, 0xfa, 0xff];
    data.extend_from_slice(b"abcde");
    assert_eq!(zlib_decode(&data, 100), Ok(b"abcde".to_vec()));
}

#[test]
fn damaged_streams_fail_instead_of_panicking() {
    assert!(zlib_decode(&[], 100).is_err());
    assert!(zlib_decode(&[0x00, 0x00, 0x00], 100).is_err(), "not zlib");
    let whole = unhex(DYNAMIC);
    assert!(
        zlib_decode(&whole[..whole.len() / 2], 1 << 20).is_err(),
        "cut short"
    );
    let mut flipped = whole.clone();
    for byte in flipped.iter_mut().skip(4).take(20) {
        *byte ^= 0xff;
    }
    let _ = zlib_decode(&flipped, 1 << 20);
    assert!(
        zlib_decode(&[0x78, 0x01, 0x07], 100).is_err(),
        "block kind 3"
    );
}

#[test]
fn the_size_limit_stops_a_large_result() {
    let out = zlib_decode(&unhex(DYNAMIC), 100);
    assert!(out.is_err_and(|e| e.contains("limit")));
}
