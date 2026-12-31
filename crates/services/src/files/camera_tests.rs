//! Tests of the camera data that a photo loses when it is uploaded (issue #1515). A new file: the closest tests, in `codecs/codecs_tests.rs`, read and
//! write pictures and have no room under 300 lines for a file that is changed without being read.

use super::super::codecs::{builtin, decode, of_type};
use super::super::tests::uploads_allowed;
use super::super::Upload;
use super::turn;
use crate::testing::{services, FakeSettings};
use headla_core::{Caller, SettingsPatch};
use headla_testkit::pictures::geotagged::{self, segment, CAMERA_DATA};
use headla_testkit::pictures::{
    HALVES_JPEG, HALVES_WEBP, LARGE_WEBP, LOSSLESS_WEBPS, MOVING_PNG, MOVING_WEBP, SIDEWAYS_JPEG,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::sync::Arc;

fn without(media: &str, bytes: &[u8]) -> Vec<u8> {
    let codec = of_type(media).unwrap();
    codec.without_camera_data(bytes.to_vec())
}

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

#[test]
fn a_photo_loses_its_place_time_and_device_and_keeps_its_turn_its_profile_and_its_picture_data() {
    assert_eq!(geotagged::all().len(), builtin().all().len(), "every codec");
    for (media, photo) in geotagged::all() {
        let kept = without(media, &photo.sent);
        for part in CAMERA_DATA {
            assert!(holds(&photo.sent, part), "{media}: the photo has it");
            assert!(!holds(&kept, part), "{media}: {part:?} is still there");
        }
        assert!(kept == photo.kept, "{media}: not the bytes to keep");
        let codec = of_type(media).unwrap();
        assert_eq!(codec.profile(&kept).as_deref(), Some(geotagged::profile()));
        assert_eq!(decode(&kept, media), decode(&photo.sent, media), "{media}");
        assert!(decode(&kept, media).is_ok(), "{media}");
        assert!(without(media, &kept) == kept, "{media}: nothing more goes");
    }
}

#[test]
fn a_picture_that_says_nothing_of_its_camera_stays_the_same_byte_for_byte() {
    let jpegs = [HALVES_JPEG, SIDEWAYS_JPEG].map(|b| ("image/jpeg", b));
    let webps = [HALVES_WEBP, MOVING_WEBP, LARGE_WEBP].map(|b| ("image/webp", b));
    let packed = LOSSLESS_WEBPS.map(|(b, ..)| ("image/webp", b));
    let all = jpegs.into_iter().chain(webps).chain(packed);
    for (media, bytes) in all.chain([("image/png", MOVING_PNG)]) {
        assert!(without(media, bytes) == bytes, "{media} {}", bytes.len());
    }
}

/// The recorded JPEG with `more` before its first table (byte 662).
fn with(more: &[u8]) -> Vec<u8> {
    [&SIDEWAYS_JPEG[..662], more, &SIDEWAYS_JPEG[662..]].concat()
}

#[test]
fn a_jpeg_keeps_only_what_it_is_drawn_from() {
    let same = |more: &[u8]| without("image/jpeg", &with(more)) == SIDEWAYS_JPEG;
    for (block, what) in [
        (segment(0xE0, &[b"JFXX\0", b"a preview"]), "a preview"),
        (
            segment(0xE2, &[b"MPF\0"]),
            "other blocks of the profile's kind",
        ),
        (segment(0xEE, &[b"Photo"]), "other blocks of Adobe's kind"),
        (
            segment(0xE1, &[b"Exif\0\0", b"II*\0"]),
            "EXIF without a turn",
        ),
        (
            segment(0xE1, &[&geotagged::exif()]),
            "EXIF without its name",
        ),
        (segment(0xBF, &[b"?"]), "a kind no JPEG has"),
        (b"stray".to_vec(), "stray bytes"),
        (vec![0xFF, 0x01, 0xFF, 0xD0, 0xFF, 0x00], "marks alone"),
    ] {
        assert!(same(&block), "{what}");
    }
    let adobe = with(&segment(0xEE, &[b"Adobe", &[0, 100, 0, 0, 0, 0, 1]]));
    assert!(
        without("image/jpeg", &adobe) == adobe,
        "how colours are mixed"
    );
    // Bytes FF may stand before a marker: they stay with a block that is kept.
    let filled = with(&[0xFF, 0xFF]);
    assert!(without("image/jpeg", &filled) == filled);
}

/// The closest test, above, puts a block beside the ones a JPEG has; here its own first block (bytes 2 to 20) is another one.
#[test]
fn the_first_block_of_a_jpeg_keeps_its_density_and_loses_the_preview_in_it() {
    let first = |fixed: &[u8], more: &[u8]| {
        let block = segment(0xE0, &[fixed, more]);
        [&SIDEWAYS_JPEG[..2], &block, &SIDEWAYS_JPEG[20..]].concat()
    };
    // The name, the version and the density: 12 bytes. The width and the height of the preview follow, then its pixels, three bytes each.
    let fixed = &SIDEWAYS_JPEG[6..18];
    assert!(fixed.starts_with(b"JFIF\0"));
    assert!(first(fixed, &[0, 0]) == SIDEWAYS_JPEG);
    for (more, what) in [
        (&b"\x02\x01before"[..], "a preview of two pixels"),
        (b"\0\0before", "pixels of a preview that has no size"),
        (b"\x02\x01", "the size of a preview that is not there"),
    ] {
        let kept = without("image/jpeg", &first(fixed, more));
        assert!(kept == SIDEWAYS_JPEG, "{what}");
    }
    // The density is that of the photo, not a fixed one.
    let dense = [&fixed[..7], &[1, 1, 44, 1, 44]].concat();
    let kept = without("image/jpeg", &first(&dense, b"\x01\x01rgb"));
    assert!(kept == first(&dense, &[0, 0]));
    // A block that ends before the size has no room for a preview, and stays.
    let short = first(fixed, &[]);
    assert!(without("image/jpeg", &short) == short);
    // Without a preview nothing changes, the bytes FF that may stand before the marker included.
    let filled = [&SIDEWAYS_JPEG[..2], &[0xFF, 0xFF], &SIDEWAYS_JPEG[2..]].concat();
    assert!(without("image/jpeg", &filled) == filled);
}

#[test]
fn the_picture_data_of_every_scan_of_a_jpeg_stay_as_they_are() {
    // After the tables: a scan with stuffed bytes, marks to start again and bytes FF in a row, a comment, a table and a second scan.
    let scan = |data: &[u8]| [segment(0xDA, &[&[1, 1, 0, 0, 63, 0]]), data.to_vec()].concat();
    let first = scan(&[
        7, 0xFF, 0, 8, 0xFF, 0xD0, 9, 0xFF, 0xFF, 0, 5, 0xFF, 0xD7, 0xFF, 0x3C, 6,
    ]);
    let (table, second) = (segment(0xC4, &[&[0; 17]]), scan(&[1, 2, 3]));
    let end = [0xFF, 0xD9];
    let head = &SIDEWAYS_JPEG[..1251];
    let sent = [
        head,
        &first,
        // A byte FF more before the marker belongs to the block after the scan, and goes with it.
        &[0xFF],
        &segment(0xFE, &[b"x"]),
        &table,
        &second,
        &end,
        b"x",
    ]
    .concat();
    let kept = [head, &first, &table, &second, &end].concat();
    assert_eq!(without("image/jpeg", &sent), kept);
}

#[test]
fn a_picture_that_is_cut_short_is_kept_to_the_cut_and_never_with_camera_data() {
    for (media, photo) in geotagged::all() {
        for cut in 0..photo.sent.len() {
            let kept = without(media, &photo.sent[..cut]);
            assert!(kept.len() <= cut, "{media}: {cut}");
            assert!(CAMERA_DATA.iter().all(|part| !holds(&kept, part)));
        }
    }
    // The last bytes of the picture data are missing: what is there is drawn.
    for (media, bytes) in [("image/jpeg", HALVES_JPEG), ("image/png", MOVING_PNG)] {
        let cut = &bytes[..bytes.len() - 20];
        assert!(without(media, cut) == cut, "{media}");
    }
    let cut = without("image/webp", &HALVES_WEBP[..500]);
    assert!(cut[8..] == HALVES_WEBP[8..500]);
}

#[test]
fn the_turn_is_read_from_either_way_of_writing_exif_and_from_one_too_short_for_more() {
    assert_eq!(turn(&geotagged::exif()).as_deref(), Some(geotagged::TURN));
    let named = [b"Exif\0\0", &geotagged::exif()[..]].concat();
    assert_eq!(turn(&named).as_deref(), Some(geotagged::TURN));
    assert_eq!(turn(b"II*\0\x08\0\0\0\0\0"), None, "an empty list");
    assert_eq!(turn(b"no exif"), None);
    // Without the four bytes after its one entry the block is shorter than the one that would replace it, and it is kept.
    let short = with(&segment(0xE1, &[b"Exif\0\0", &geotagged::TURN[..22]]));
    assert!(without("image/jpeg", &short) == short);
}

/// The closest tests of the service, in `files_tests.rs`, have no room for this one.
#[tokio::test]
async fn the_item_of_a_photo_tells_of_the_bytes_that_are_kept_and_the_setting_keeps_them_all() {
    let (mut s, _) = services(uploads_allowed());
    let caller = Caller::system(Some("ada".into()));
    let photo = geotagged::jpeg();
    let up = |bytes: &[u8]| Upload {
        filename: "photo.jpg".into(),
        bytes: bytes.to_vec(),
        ..Upload::default()
    };
    for (keep, stored) in [(false, &photo.kept), (true, &photo.sent)] {
        let patch = SettingsPatch::from_json(&json!({"keep_camera_data": keep})).unwrap();
        s.settings.update(&patch, &caller).await.unwrap();
        let item = s.files.upload(up(&photo.sent), &caller).await.unwrap();
        assert_eq!(item["size"], stored.len(), "{keep}");
        let sum: String = Sha256::digest(stored)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(item["checksum"], sum, "{keep}");
    }
    // Whether the project keeps the data is not known, so nothing is kept. A file that is no picture has no such question.
    s.files.settings = Arc::new(FakeSettings::unreadable());
    assert!(s.files.upload(up(&photo.sent), &caller).await.is_err());
    assert!(s.files.upload(up(b"plain words"), &caller).await.is_ok());
}
