//! Tests of unpacking: the three kinds of DEFLATE block (made by Python's zlib), and what is refused.

use super::*;
use crate::files::vectors::{unhex, DYNAMIC, FIXED, STORED, TEXT_HEX};

const LIMIT: usize = 1 << 20;

#[test]
fn a_stream_of_dynamic_fixed_and_stored_blocks_unpacks_to_its_text() {
    let text = unhex(TEXT_HEX);
    for (name, stream) in [("dynamic", DYNAMIC), ("fixed", FIXED), ("stored", STORED)] {
        assert_eq!(zlib(&unhex(stream), LIMIT), Some(text.clone()), "{name}");
    }
}

#[test]
fn a_stream_that_unpacks_to_more_than_the_limit_is_refused() {
    let text = unhex(TEXT_HEX);
    assert!(zlib(&unhex(DYNAMIC), text.len()).is_some());
    assert_eq!(zlib(&unhex(DYNAMIC), text.len() - 1), None);
    assert_eq!(zlib(&unhex(STORED), 10), None);
}

#[test]
fn damaged_streams_are_refused_and_never_panic() {
    let good = unhex(DYNAMIC);
    for cut in 0..good.len() {
        let _ = zlib(&good[..cut], LIMIT);
    }
    for at in 0..good.len() {
        let mut bent = good.clone();
        bent[at] ^= 0x55;
        let _ = zlib(&bent, LIMIT);
    }
    assert_eq!(zlib(&[], LIMIT), None);
    assert_eq!(zlib(&[0x78], LIMIT), None);
    // A head that is not zlib's: wrong method, a head that is not a multiple of 31, a preset dictionary.
    for head in [[0x79u8, 0x9C], [0x78, 0x9D], [0x78, 0xBB]] {
        let mut stream = good.clone();
        stream[..2].copy_from_slice(&head);
        assert_eq!(zlib(&stream, LIMIT), None, "{head:?}");
    }
    // A block of a kind that does not exist.
    assert_eq!(deflate(&[0b0000_0111], LIMIT), None);
}

#[test]
fn a_stored_block_whose_length_check_fails_is_refused() {
    // Last block, stored: length 3 and a check that is not its complement.
    assert_eq!(deflate(&[1, 3, 0, 0, 0, b'a', b'b', b'c'], LIMIT), None);
    assert_eq!(
        deflate(&[1, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c'], LIMIT),
        Some(b"abc".to_vec())
    );
}

#[test]
fn a_copy_that_reaches_before_the_start_is_refused() {
    // Fixed block: the length-3 symbol (257) with distance 1, with nothing written before it.
    let bits = [0b0000_0011u8, 0b0000_0010, 0b0000_0000];
    assert_eq!(deflate(&bits, LIMIT), None);
}
