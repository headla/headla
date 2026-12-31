//! Tests of the size of a picture as the codecs read it (issue #287): one that would take too much memory, or whose parts say different sizes, is
//! refused before its pixels are read, and a damaged one is an error; and of how many bytes a copy is said to take (issue #1579). A file of its own: `codecs_tests.rs`, which had the first of them, has no
//! room for the others under 300 lines.

use super::*;
use headla_testkit::pictures::{extended_webp, plain_jpeg, LARGE_WEBP};

/// The recorded picture with the size in its header changed to `w` by `h`, and nothing else.
fn claiming(bytes: &[u8], kind: &str, w: u16, h: u16) -> Vec<u8> {
    let mut b = bytes.to_vec();
    if kind == "image/jpeg" {
        // The baseline frame header: FF C0, length (2), precision (1), height (2), width (2).
        let at = b.windows(2).position(|p| p == [0xFF, 0xC0]).unwrap();
        b[at + 5..at + 7].copy_from_slice(&h.to_be_bytes());
        b[at + 7..at + 9].copy_from_slice(&w.to_be_bytes());
    } else {
        // A lossy WebP: after RIFF, WEBP, "VP8 ", its length, the frame tag and the start code come 14 bits of width and of height.
        b[26..28].copy_from_slice(&w.to_le_bytes());
        b[28..30].copy_from_slice(&h.to_le_bytes());
    }
    b
}

#[test]
fn a_picture_that_claims_more_pixels_than_allowed_is_refused_before_it_is_read() {
    for (bytes, kind, side) in [
        (HALVES_JPEG, "image/jpeg", 60_000),
        (HALVES_WEBP, "image/webp", 16_000),
    ] {
        assert!(u64::from(side) * u64::from(side) > u64::from(MOST_PIXELS));
        let started = std::time::Instant::now();
        let e = decode(&claiming(bytes, kind, side, side), kind).unwrap_err();
        assert!(e.contains("52 million pixels"), "{kind}: {e}");
        assert!(started.elapsed().as_secs() < 2, "{kind} refused at once");
    }
    let large = decode(LARGE_WEBP, "image/webp").unwrap_err();
    assert!(large.contains("52 million pixels"), "{large}");
    let none = decode(&claiming(HALVES_JPEG, "image/jpeg", 640, 0), "image/jpeg").unwrap_err();
    assert!(none.contains("does not say its size"), "{none}");
    // 8000 by 6500 is the most there may be (issue #1072): it is read, and one more row of pixels is refused.
    let most = decode(&plain_jpeg(8000, 6500), "image/jpeg").unwrap();
    assert_eq!((most.width, most.height), (8000, 6500));
    let dot = transform::apply(most, &width("1")).unwrap();
    assert!(near(&dot, (0, 0), [128; 3]), "its average: {:?}", dot.rgba);
    let over = decode(&plain_jpeg(8000, 6501), "image/jpeg").unwrap_err();
    assert!(over.contains("52 million pixels"), "{over}");
    // A size inside the limit is read as usual.
    let unchanged = claiming(HALVES_JPEG, "image/jpeg", 640, 400);
    assert_eq!(decode(&unchanged, "image/jpeg").unwrap().width, 640);
}

#[test]
fn a_damaged_picture_is_an_error_and_never_a_panic() {
    for (bytes, kind) in [(HALVES_JPEG, "image/jpeg"), (HALVES_WEBP, "image/webp")] {
        for cut in (0..bytes.len()).step_by(37) {
            let _ = decode(&bytes[..cut], kind);
        }
        assert!(
            decode(&bytes[..20], kind).is_err(),
            "{kind}: a header alone"
        );
        let half = decode(&bytes[..20], kind).unwrap_err();
        assert!(half.contains("damaged"), "{kind}: {half}");
        for at in (0..bytes.len()).step_by(11) {
            let mut flipped = bytes.to_vec();
            flipped[at] ^= 0x5A;
            let _ = decode(&flipped, kind);
        }
        assert!(decode(b"not a picture", kind).is_err(), "{kind}");
    }
}

const WEBP: &str = "image/webp";

/// The frame of a plain WebP: what its one chunk holds.
fn frame(webp: &[u8]) -> &[u8] {
    let len = u32::from_le_bytes(webp[16..20].try_into().unwrap()) as usize;
    &webp[20..20 + len]
}

/// Extended files whose header says 10 by 10 pixels (or what `why` says) and which hold a larger frame, with what the refusal has to say.
fn larger_inside() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    let bomb = claiming(HALVES_WEBP, WEBP, 16_383, 16_383);
    let (lossy, lossless) = (frame(&bomb), frame(LARGE_WEBP));
    let (small, other) = ((10, 10), "another size");
    // Where the frame is (0, 0), its size less one (9 by 9), its time and its flags, then the chunk of its picture.
    let place = [0, 0, 0, 0, 0, 0, 9, 0, 0, 9, 0, 0, 100, 0, 0, 0];
    let picture = [b"VP8 ", &(lossy.len() as u32).to_le_bytes()[..], lossy].concat();
    let moving = [&place[..], &picture].concat();
    let animated: [(&[u8; 4], &[u8]); 2] = [(b"ANIM", &[0; 6]), (b"ANMF", &moving)];
    vec![
        (
            "a lossy frame",
            extended_webp(0, small, &[(b"VP8 ", lossy)]),
            other,
        ),
        (
            "a lossless frame",
            extended_webp(0, small, &[(b"VP8L", lossless)]),
            other,
        ),
        (
            "a second frame, after a chunk of odd length",
            extended_webp(
                0,
                (640, 400),
                &[
                    (b"VP8 ", frame(HALVES_WEBP)),
                    (b"note", b"odd"),
                    (b"VP8L", lossless),
                ],
            ),
            other,
        ),
        (
            "a frame of an animation",
            extended_webp(2, small, &animated),
            "animation",
        ),
        (
            "a frame of an animation that does not say it is one",
            extended_webp(0, small, &animated),
            "animation",
        ),
        (
            "a header as large as its frame",
            extended_webp(0, (16_383, 16_383), &[(b"VP8 ", lossy)]),
            "52 million pixels",
        ),
    ]
}

/// The closest test, `a_picture_that_claims_more_pixels_than_allowed_is_refused_before_it_is_read`, has files whose one size is too large; here
/// the header is small and the size the decoder takes its memory from is the one of the frame inside. The decoder compares the two only after it
/// has read the pixels and then calls the file damaged, so the words of the refusal say that it never started.
#[test]
fn a_webp_whose_frame_is_larger_than_its_header_says_is_refused_before_the_frame_is_read() {
    for (what, bytes, says) in larger_inside() {
        let started = std::time::Instant::now();
        let e = decode(&bytes, WEBP).unwrap_err();
        assert!(e.contains(says), "{what}: {e}");
        assert!(started.elapsed().as_secs() < 2, "{what}: refused at once");
    }
}

/// `webp` with the length its last chunk (of `len` bytes) claims changed to 4 GB.
fn claiming_4_gb(mut webp: Vec<u8>, len: usize) -> Vec<u8> {
    let at = webp.len() - len - 4;
    webp[at..at + 4].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
    webp
}

/// The decoder takes as much memory for the metadata as its chunk claims to hold. The closest test, the one above, is of frames.
#[test]
fn a_webp_chunk_that_claims_more_bytes_than_the_file_has_is_refused_when_it_would_be_read() {
    let picture = (b"VP8 ", frame(HALVES_WEBP));
    let with = |kind| extended_webp(0, (640, 400), &[picture, (kind, b"abcd")]);
    for kind in [b"EXIF", b"ICCP", b"ALPH", b"VP8L"] {
        let bytes = claiming_4_gb(with(kind), 4);
        let e = decode(&bytes, WEBP).unwrap_err();
        assert!(e.contains("damaged"), "{kind:?}: {e}");
        assert_eq!(of_type(WEBP).unwrap().profile(&bytes), None);
    }
    for sound in [with(b"EXIF"), claiming_4_gb(with(b"note"), 4)] {
        let img = decode(&sound, WEBP).unwrap();
        assert!((img.width, img.height) == (640, 400) && halves(&img));
    }
}

/// The limits given to the `image` crate stand behind the checks of the size above, which refuse a picture first, so no picture of the other
/// tests reaches them: this holds their values and what a person is told.
#[test]
fn the_decoder_is_given_the_limit_of_the_largest_picture_allowed() {
    let given = limits();
    assert_eq!(given.max_alloc, Some(208_000_000));
    assert_eq!(given.max_image_width, Some(52_000_000));
    assert_eq!(given.max_image_height, Some(52_000_000));
    let over = image::error::LimitError::from_kind(image::error::LimitErrorKind::DimensionError);
    assert!(why(ImageError::Limits(over)).contains("52 million pixels"));
}

/// A picture with the soft shapes and the grain of a photo.
fn grainy(width: u32, height: u32) -> Image {
    let mut seed = 1u32;
    let mut grain = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed >> 28) - 7.5
    };
    let mut rgba = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let shape = (f64::from(x) / 9.0).sin() * 50.0 + (f64::from(y) / 7.0).cos() * 50.0;
            let all = 128.0 + shape + grain();
            rgba.extend([all + grain(), all, all - grain()].map(|c| c as u8));
            rgba.push(255);
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

/// Issue #1579. Extends no test: the closest, in `codecs_tests.rs`, `a_lower_jpeg_quality_gives_fewer_bytes_and_a_see_through_pixel_becomes_white`, has a picture of two
/// plain halves, which takes far fewer bytes than a photo.
#[test]
fn the_likely_size_of_a_copy_is_near_the_size_a_photo_takes_in_its_format_and_quality() {
    let img = grainy(400, 300);
    // For 1000 pixels, from seven photos of 512 by 512 pixels: 980 to 1980 bytes as a WebP, and as a JPEG 44 to 172 at quality 10, 145 to 661 at
    // 80 and 482 to 2150 at 100. A PNG is not packed, so its size is nearly exact.
    for (id, quality, likely) in [
        ("png", None, 3000),
        ("webp", None, 1500),
        ("jpeg", Some(10), 90),
        ("jpeg", Some(50), 150),
        ("jpeg", Some(80), 300),
        ("jpeg", None, 300),
        ("jpeg", Some(95), 600),
        ("jpeg", Some(100), 900),
    ] {
        let all = builtin();
        let codec = all.get(id).unwrap();
        assert_eq!(codec.likely(1000, quality), likely, "{id} {quality:?}");
        let made = codec.encode(&img, None, quality).unwrap().len() as u64;
        let said = codec.likely(400 * 300, quality);
        let near = made / 2..=made * 2;
        assert!(near.contains(&said), "{id} {quality:?}: {said} for {made}");
    }
}
