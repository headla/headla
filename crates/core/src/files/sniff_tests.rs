//! Tests of reading what a file is from its first bytes.

use super::*;
use crate::files::vectors::found;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 2, 0, 0, 0]);
    b
}

#[test]
fn a_png_says_its_size() {
    assert_eq!(found(&png(640, 480)), (Some("image/png"), Some((640, 480))));
}

#[test]
fn a_gif_says_its_size() {
    let mut b = b"GIF89a".to_vec();
    b.extend([0x20, 0x01, 0x10, 0x00]);
    assert_eq!(found(&b), (Some("image/gif"), Some((288, 16))));
}

/// Runs `test` on a thread of its own. A walk of JPEG segments that never ends would hang every test run, so after five seconds this ends
/// the whole test process with a failure: a fault that loops is found at once (merge gate of #289).
fn soon(test: impl FnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        test();
        let _ = tx.send(());
    });
    match rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(()) => {}
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => panic!("the test failed"),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            eprintln!("the walk of the segments of a JPEG did not end");
            std::process::exit(101);
        }
    }
}

/// The frame of a JPEG 200 wide and 300 high.
const FRAME: [u8; 10] = [0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x00, 0xC8, 0x03];

/// JPEGs whose frame comes after segments of each kind the walk steps over, with what each one tests.
fn walked() -> Vec<(&'static str, Vec<u8>)> {
    let soi = [0xFF, 0xD8];
    let app0 = [0xFF, 0xE0, 0x00, 0x04, 0xAA, 0xBB];
    [
        ("a fill byte", vec![&soi[..], &[0xFF], &FRAME]),
        ("the frame right after the start", vec![&soi[..], &FRAME]),
        (
            "a marker with no length after a segment",
            vec![&soi[..], &app0, &[0xFF, 0x01], &FRAME],
        ),
        (
            "a restart marker after a segment",
            vec![&soi[..], &app0, &[0xFF, 0xD3], &FRAME],
        ),
        (
            "a segment with nothing in it after another",
            vec![&soi[..], &app0, &[0xFF, 0xE1, 0x00, 0x02], &FRAME],
        ),
        (
            "a table, whose marker is among the frame markers but is not one",
            vec![&soi[..], &[0xFF, 0xC4, 0x00, 0x04, 0x00, 0x00], &FRAME],
        ),
        (
            "stray bytes between two segments, which decoders accept (#964)",
            vec![&soi[..], &app0, &[0x00, 0x12, 0x34], &FRAME],
        ),
    ]
    .into_iter()
    .map(|(what, parts)| (what, parts.concat()))
    .collect()
}

#[test]
fn a_jpeg_walk_steps_over_fill_bytes_markers_without_length_empty_segments_and_tables() {
    // Merge gate of #289: each segment kind moves the walk by its own length, and a wrong step finds no frame, another size or never ends.
    soon(|| {
        for (what, bytes) in walked() {
            let size = (Some("image/jpeg"), Some((200, 300)));
            assert_eq!(found(&bytes), size, "{what}");
        }
    });
}

#[test]
fn a_jpeg_says_its_size_after_the_segments_that_come_first() {
    soon(|| {
        // SOI, an APP0 segment of 16 bytes, then SOF0: 8 bits, height 300, width 200.
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        b.extend([0u8; 14]);
        b.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x00, 0xC8, 0x03]);
        assert_eq!(found(&b), (Some("image/jpeg"), Some((200, 300))));
        assert_eq!(
            found(&[0xFF, 0xD8, 0xFF]),
            (None, None),
            "no frame: not a picture"
        );
        assert!(
            jpeg_needs_more(&b[..20]),
            "the frame comes after these bytes: read on"
        );
        assert!(!jpeg_needs_more(&b), "the size is there");
        assert!(!jpeg_needs_more(b"%PDF-1.7"), "not a JPEG");
        let mut cut = b[..6].to_vec();
        cut.extend([0u8; 9]);
        assert!(
            jpeg_needs_more(&cut),
            "a segment runs past the end: read on"
        );
    });
}

#[test]
fn a_broken_jpeg_never_asks_for_more_bytes() {
    soon(|| {
        // Issue #289: the start of a JPEG, then zeros where a segment should begin.
        let mut zeros = vec![0xFF, 0xD8, 0xFF];
        zeros.extend([0u8; 4096]);
        assert!(!jpeg_needs_more(&zeros), "zeros after the start");
        let mut stray = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0];
        stray.extend([0x12; 64]);
        assert!(!jpeg_needs_more(&stray), "no marker after a segment");
        assert_eq!(
            found(&stray),
            (None, None),
            "stray bytes to the end: no frame"
        );
        // Issue #1005: a real JPEG cut inside a run of stray bytes before its frame is not read further, so it stays unknown. The whole file
        // is a picture.
        let whole = &walked()[6].1;
        let cut = &whole[..whole.len() - FRAME.len() - 1];
        assert!(!jpeg_needs_more(cut), "cut inside stray bytes");
        assert_eq!(found(cut), (None, None), "cut inside stray bytes");
        assert_eq!(found(whole), (Some("image/jpeg"), Some((200, 300))));
        let scan = [0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x04, 0, 0, 0xFF, 0xE0];
        assert!(!jpeg_needs_more(&scan), "image data before any frame");
        let short = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01, 0xFF, 0xE0];
        assert!(
            !jpeg_needs_more(&short),
            "a segment shorter than its own length field"
        );
        assert!(
            !jpeg_needs_more(&[0xFF, 0xD8, 0xFF, 0xD9]),
            "the end before any frame"
        );
    });
}

#[test]
fn a_webp_says_its_size_in_each_of_its_three_forms() {
    let riff = |chunk: &[u8; 4]| {
        let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
        b.extend(chunk);
        b.extend([0u8; 4]);
        b
    };
    let mut extended = riff(b"VP8X");
    extended.extend([0u8; 4]);
    extended.extend([0x1F, 0x03, 0x00, 0xE7, 0x01, 0x00]);
    assert_eq!(found(&extended), (Some("image/webp"), Some((800, 488))));
    let mut lossy = riff(b"VP8 ");
    lossy.extend([0u8; 3]);
    lossy.extend([0x9D, 0x01, 0x2A, 0x40, 0x01, 0xF0, 0x00]);
    assert_eq!(found(&lossy), (Some("image/webp"), Some((320, 240))));
    lossy[23] = 0;
    assert_eq!(found(&lossy), (None, None), "no start code");
    let mut lossless = riff(b"VP8L");
    lossless.push(0x2F);
    let bits: u32 = 99 | (49 << 14);
    lossless.extend(bits.to_le_bytes());
    assert_eq!(found(&lossless), (Some("image/webp"), Some((100, 50))));
    lossless[20] = 0;
    assert_eq!(found(&lossless), (None, None), "no signature");
}

#[test]
fn a_picture_of_no_size_is_not_a_picture() {
    assert_eq!(found(&png(0, 10)), (None, None));
    assert_eq!(found(&png(10, 70_000)), (None, None));
    assert_eq!(found(b"\x89PNG\r\n\x1a\n"), (None, None), "cut short");
}

#[test]
fn documents_archives_and_text_are_known_and_other_bytes_are_not() {
    assert_eq!(found(b"%PDF-1.7\n..."), (Some("application/pdf"), None));
    assert_eq!(found(b"PK\x03\x04rest"), (Some("application/zip"), None));
    assert_eq!(
        found("hello, wörld\nline two\t".as_bytes()),
        (Some("text/plain"), None)
    );
    assert_eq!(found(&[0, 1, 2, 3, 0xFF, 0xFE]), (None, None));
    assert_eq!(found(b""), (None, None));
    assert_eq!(found(b"text with a \0 inside"), (None, None));
}

#[test]
fn a_picture_that_claims_the_wrong_type_is_what_its_bytes_say() {
    // Script written as text is text, never an image or a page.
    let s = sniff(b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>");
    assert_eq!(s.map(|s| s.content_type), Some("text/plain"));
    let html = sniff(b"<html><script>alert(1)</script></html>");
    assert_eq!(html.map(|s| s.content_type), Some("text/plain"));
}

#[test]
fn text_cut_in_the_middle_of_a_character_is_still_text() {
    // The sample of 8192 bytes ends between the two bytes of a character.
    let b = format!("a{}", "é".repeat(5000)).into_bytes();
    assert!(is_text(&b));
}
