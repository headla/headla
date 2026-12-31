//! Tests of the memory of the code tables of a lossless WebP as the codec checks it (issue #1083). A file of its own: the closest
//! tests, in `codecs_sizes_tests.rs`, are of files whose sizes in pixels or bytes say too much; here every size is small and true, and the memory is asked for by the packed data.

use super::super::super::decode;
use super::*;
use headla_testkit::pictures::{extended_webp, HALVES_WEBP, LOSSLESS_WEBPS};
use headla_testkit::webp_stream::{deep, grouped, Stream};

const WEBP: &str = "image/webp";

/// The body of the first chunk of this kind.
fn body<'a>(webp: &'a [u8], wanted: &[u8]) -> Option<&'a [u8]> {
    chunks(webp).find(|(kind, _)| *kind == wanted)?.1
}

/// A stream whose 65,536 groups have five codes of the longest kind each.
fn bomb() -> Stream {
    let mut s = grouped(65_536);
    for _ in 0..65_536 * 5 {
        s.code(&deep(15));
    }
    s
}

/// The decoder of the `image` crate held 700 MB for this file, a picture of 10 by 10 pixels, before its tables were counted.
#[test]
fn a_small_webp_that_asks_for_many_large_code_tables_is_refused_wherever_the_frame_is() {
    let plain = bomb().webp((10, 10));
    assert!(plain.len() < 6_000_000, "{} bytes", plain.len());
    let frame = body(&plain, b"VP8L").unwrap();
    // One byte before the stream says how it is packed: 1 is lossless, the bits above it are a filter.
    let see_through = [&[0b0101], &bomb().bytes[..]].concat();
    let lossy = body(HALVES_WEBP, b"VP8 ").unwrap();
    let with = extended_webp(16, (640, 400), &[(b"ALPH", &see_through), (b"VP8 ", lossy)]);
    let extended = extended_webp(0, (10, 10), &[(b"VP8L", frame)]);
    for (what, bytes) in [("plain", plain), ("extended", extended), ("alpha", with)] {
        let e = decode(&bytes, WEBP).unwrap_err();
        assert!(e.contains("too much memory"), "{what}: {e}");
    }
}

#[test]
fn a_chunk_the_decoder_does_not_read_as_a_lossless_frame_is_not_counted() {
    let stream = bomb().bytes;
    // After the one chunk of a plain WebP the decoder reads nothing.
    let mut plain = HALVES_WEBP.to_vec();
    let packed = [&[1], &stream[..]].concat();
    plain.extend([b"ALPH", &(packed.len() as u32).to_le_bytes()[..], &packed].concat());
    assert_eq!(decode(&plain, WEBP).unwrap().width, 640);
    // What is see-through as plain bytes (0) is no stream.
    let raw = [&[0], &stream[..]].concat();
    let lossy = body(HALVES_WEBP, b"VP8 ").unwrap();
    let with = extended_webp(16, (640, 400), &[(b"ALPH", &raw), (b"VP8 ", lossy)]);
    assert_eq!(decode(&with, WEBP).unwrap().width, 640);
}

#[test]
fn recorded_lossless_pictures_are_read() {
    for (i, (bytes, _, _)) in LOSSLESS_WEBPS.into_iter().enumerate() {
        let (width, _) = sniff(bytes).unwrap().size.unwrap();
        assert_eq!(decode(bytes, WEBP).unwrap().width, width, "picture {i}");
    }
}

/// The closest test, `a_damaged_picture_is_an_error_and_never_a_panic` in `codecs_tests.rs`, has no lossless picture. Here the decoder is also
/// asked without the check: what the check calls damaged, the decoder cannot read either, so no picture that was sent before is refused.
#[test]
fn a_damaged_lossless_picture_never_panics_and_only_what_the_decoder_refuses_is_damaged() {
    let mut damaged = 0;
    for (bytes, _, _) in LOSSLESS_WEBPS {
        for at in 20..bytes.len().min(700) {
            let mut bent = bytes.to_vec();
            bent[at] ^= 0x24;
            if fit(&bent) == Err(DAMAGED.into()) {
                damaged += 1;
                let read = super::super::read_with(&bent, super::super::ImageFormat::WebP);
                assert!(read.is_err(), "byte {at} of {} bytes", bytes.len());
            }
        }
    }
    assert!(damaged > 100, "{damaged} streams were damaged");
}

#[test]
fn a_picture_of_52_million_pixels_is_the_largest_whose_tables_are_counted_and_it_is_read() {
    let mut s = Stream::default();
    s.put(0, 3);
    for _ in 0..5 {
        s.one(0);
    }
    let (most, over) = (s.webp((8000, 6500)), s.webp((8000, 6501)));
    assert_eq!(fit(&most), Ok(&most[..]));
    assert_eq!(fit(&over), Err(too_large()));
    let read = decode(&most, WEBP).unwrap();
    assert_eq!((read.width, read.height), (8000, 6500));
}
