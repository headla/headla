//! Tests of reading video and audio from their first bytes (issue #964, follow-ups in #1005). They were in `sniff_tests.rs`, which had no
//! room for the #1005 cases under the 300-line limit.

use super::plays;
use crate::files::vectors::found;

/// The first bytes of an ISO media file (MP4, M4V, MOV): an `ftyp` box of 24 bytes with this brand.
fn iso(brand: &[u8; 4]) -> Vec<u8> {
    [
        &[0, 0, 0, 0x18][..],
        b"ftyp",
        brand,
        &[0, 0, 0, 0],
        b"isommp42",
    ]
    .concat()
}

/// `count` MPEG frames, each this 4-byte header followed by zeros up to `length` bytes.
fn frames(header: [u8; 4], length: usize, count: usize) -> Vec<u8> {
    let mut one = header.to_vec();
    one.resize(length, 0);
    one.repeat(count)
}

/// An MPEG-1 layer III header: 128 kbit/s at 44 100 Hz, no padding, so a frame is 144 000 × 128 / 44 100 = 417 bytes.
const MPEG1: [u8; 4] = [0xFF, 0xFB, 0x90, 0x64];

#[test]
fn video_and_audio_are_known_by_their_first_bytes_and_text_that_starts_like_them_is_not() {
    // Issue #964: one sample header per format, so a browser is told what it plays.
    let ebml = [
        0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81, 0x01, 0x42, 0x82, 0x84,
    ];
    let ogg = |codec: &[u8]| [&b"OggS\0\x02"[..], &[0; 20], &[1, 30], codec].concat();
    let fmt = [&b"RIFF\x24\0\0\0WAVEfmt "[..], &[16, 0, 0, 0, 1, 0, 2, 0]].concat();
    let cases: [(&str, Vec<u8>); 9] = [
        ("video/mp4", iso(b"mp42")),
        ("video/x-m4v", iso(b"M4V ")),
        ("video/quicktime", iso(b"qt  ")),
        ("video/webm", [&ebml[..], b"webm"].concat()),
        ("video/ogg", ogg(b"\x80theora")),
        ("audio/ogg", ogg(b"\x01vorbis")),
        ("audio/mpeg", b"ID3\x04\0\0\0\0\0\x0a".to_vec()),
        ("audio/mpeg", frames(MPEG1, 417, 2)),
        ("audio/wav", fmt),
    ];
    for (want, bytes) in cases {
        assert_eq!(found(&bytes), (Some(want), None), "{want}");
        assert!(plays(want), "{want} is played in the page");
    }
    for text in [
        "abcdftypmp42",
        "ID3 tags are",
        "OggS is a word",
        "RIFF1234WAVEfmt is a chunk",
    ] {
        assert_eq!(found(text.as_bytes()).0, Some("text/plain"), "{text}");
    }
    assert_eq!(
        found(&[&ebml[..], b"matroska"].concat()),
        (None, None),
        "not WebM"
    );
    assert!(!plays("text/plain") && !plays("image/svg+xml"));
}

// A new test: the closest, `video_and_audio_are_known_by_their_first_bytes_and_text_that_starts_like_them_is_not`, sets up the same headers,
// but these cases would take it past 50 lines.
#[test]
fn mp3_headers_with_a_reserved_field_are_not_sound_and_only_pictures_and_media_are_inline() {
    use crate::files::is_inline;
    // A size byte with its top bit set, a reserved MPEG version (01), a reserved sample rate (11), the "free" and the bad bit rate (0, 15),
    // layer II, not 11 sync bits (#1005).
    for bytes in [
        b"ID3\x04\0\0\0\0\0\x80".to_vec(),
        frames([0xFF, 0xEB, 0x90, 0x64], 417, 2),
        frames([0xFF, 0xFB, 0x9C, 0x64], 417, 2),
        frames([0xFF, 0xFB, 0x00, 0x64], 417, 2),
        frames([0xFF, 0xFB, 0xF0, 0x64], 417, 2),
        frames([0xFF, 0xFD, 0x90, 0x64], 417, 2),
        frames([0xFF, 0x7B, 0x90, 0x64], 417, 2),
        frames([0xFE, 0xFB, 0x90, 0x64], 417, 2),
    ] {
        assert_ne!(found(&bytes).0, Some("audio/mpeg"), "{bytes:x?}");
    }
    assert_eq!(found(b"ID3\x04\0\0\0\0\0\x7f").0, Some("audio/mpeg"));
    for inline in ["image/png", "image/webp", "video/mp4", "audio/mpeg"] {
        assert!(is_inline(inline), "{inline} is shown in the page");
    }
    for download in ["text/plain", "image/svg+xml", "application/pdf"] {
        assert!(!is_inline(download), "{download} is a download");
    }
}

// A new test: the closest, `video_and_audio_are_known_by_their_first_bytes_and_text_that_starts_like_them_is_not`, is at its 50-line limit.
#[test]
fn only_video_brands_of_an_ftyp_box_are_video() {
    // Issue #1005: pictures (AVIF, HEIF), M4A sound and 3GP start with an `ftyp` box too; a browser cannot show them as `video/mp4`.
    for brand in [
        b"avif", b"avis", b"heic", b"heix", b"mif1", b"msf1", b"M4A ", b"M4B ", b"3gp4", b"3g2a",
        b"abcd",
    ] {
        assert_eq!(
            found(&iso(brand)),
            (None, None),
            "{}",
            String::from_utf8_lossy(brand)
        );
    }
    for brand in [b"isom", b"iso2", b"mp41", b"mp42", b"avc1", b"dash"] {
        let name = String::from_utf8_lossy(brand);
        assert_eq!(found(&iso(brand)), (Some("video/mp4"), None), "{name}");
    }
    assert_eq!(found(&iso(b"M4VH")).0, Some("video/x-m4v"));
}

// A new test: the closest, `mp3_headers_with_a_reserved_field_are_not_sound_and_only_pictures_and_media_are_inline`, checks fields of one
// header; these cases are about the second header and would take it past 50 lines.
#[test]
fn an_mpeg_frame_is_sound_only_when_a_second_frame_starts_where_the_first_ends() {
    // Issue #1005: three bytes of structure match many binary files, so one header alone is not sound.
    let lone = [&MPEG1[..], &[0x5A; 2000]].concat();
    assert_eq!(found(&lone), (None, None), "one header, then other bytes");
    assert_eq!(
        found(&MPEG1),
        (None, None),
        "one header and nothing after it"
    );
    assert_eq!(
        found(&frames(MPEG1, 418, 2)).0,
        None,
        "the second header one byte late"
    );
    assert_eq!(
        found(&frames(MPEG1, 416, 2)).0,
        None,
        "the second header one byte early"
    );
    // The padding bit adds one byte: 418. The next frame of a stream may have a checksum when the first has none (0xFA, not 0xFB).
    let padded = [
        frames([0xFF, 0xFB, 0x92, 0x64], 418, 1),
        frames([0xFF, 0xFA, 0x90, 0x64], 417, 1),
    ]
    .concat();
    assert_eq!(
        found(&padded).0,
        Some("audio/mpeg"),
        "padded, then checksum"
    );
    // MPEG-2 layer III, 80 kbit/s at 22 050 Hz: 72 000 × 80 / 22 050 = 261 bytes.
    assert_eq!(
        found(&frames([0xFF, 0xF3, 0x90, 0x64], 261, 2)).0,
        Some("audio/mpeg"),
        "MPEG-2"
    );
    // MPEG-2.5 layer III, 8 kbit/s at 8 000 Hz: 72 000 × 8 / 8 000 = 72 bytes.
    assert_eq!(
        found(&frames([0xFF, 0xE3, 0x18, 0x64], 72, 2)).0,
        Some("audio/mpeg"),
        "MPEG-2.5"
    );
    // A second header of another sample rate (48 000 Hz) or another MPEG version is not the same stream.
    let rate = [
        frames(MPEG1, 417, 1),
        frames([0xFF, 0xFB, 0x94, 0x64], 384, 1),
    ]
    .concat();
    assert_eq!(found(&rate).0, None, "another sample rate");
    let version = [
        frames(MPEG1, 417, 1),
        frames([0xFF, 0xF3, 0x90, 0x64], 261, 1),
    ]
    .concat();
    assert_eq!(found(&version).0, None, "another MPEG version");
}
