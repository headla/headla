//! Tests of the limits of an upload: size, allowed types, and the text of the settings.

use super::*;

#[test]
fn by_default_pictures_video_audio_pdf_and_text_up_to_25_mib_are_allowed() {
    let l = Limits::default();
    for ok in [
        "image/png",
        "image/jpeg",
        "image/gif",
        "image/webp",
        "application/pdf",
        "text/plain",
        "text/csv",
        // Issue #964: the video and audio a browser plays.
        "video/mp4",
        "video/x-m4v",
        "video/quicktime",
        "video/webm",
        "video/ogg",
        "audio/ogg",
        "audio/mpeg",
        "audio/wav",
    ] {
        assert!(l.allows(ok), "{ok}");
    }
    for no in [
        "image/svg+xml",
        "text/html",
        "application/zip",
        "application/x-msdownload",
        "",
    ] {
        assert!(!l.allows(no), "{no}");
    }
    assert!(l.fits(1) && l.fits(DEFAULT_MAX_BYTES) && !l.fits(0) && !l.fits(DEFAULT_MAX_BYTES + 1));
}

#[test]
fn a_family_allows_every_type_in_it() {
    let l = Limits::from_text(None, Some("image/*, application/pdf")).unwrap();
    assert!(l.allows("image/png") && l.allows("image/svg+xml") && l.allows("application/pdf"));
    assert!(!l.allows("text/plain") && !l.allows("imagex/png"));
}

#[test]
fn the_settings_are_read_as_text_and_a_wrong_one_says_which() {
    let l = Limits::from_text(Some(" 1048576 "), Some("IMAGE/PNG")).unwrap();
    assert_eq!(
        (l.max_bytes, l.types),
        (1_048_576, vec!["image/png".to_string()])
    );
    assert_eq!(
        Limits::from_text(Some(""), Some("")).unwrap(),
        Limits::default()
    );
    for bad in ["0", "-5", "ten", "1.5"] {
        let e = Limits::from_text(Some(bad), None).unwrap_err();
        assert!(e.contains("HEADLA_FILES_MAX_BYTES"), "{e}");
    }
    for bad in ["png", "image/", "/png", "image/png,", "a b/c", "image/**"] {
        let e = Limits::from_text(None, Some(bad)).unwrap_err();
        assert!(e.contains("HEADLA_FILES_TYPES"), "{bad}: {e}");
    }
}
