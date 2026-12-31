//! Tests of the formats of a copy served for a kept file (issue #287): the format asked for, the key it is kept under, and what of the original
//! it keeps. A file of its own: the closest tests, in `serve_tests.rs`, whose store and `serve` these use, have no room under 300 lines.

use super::*;
use crate::files::codecs;
use headla_testkit::pictures::{HALVES_JPEG, MOVING_PNG, SIDEWAYS_JPEG};

/// Issue #287: a JPEG keeps its format, or is written in the one asked for, and the copy is kept under a key that names it.
#[tokio::test]
async fn a_jpeg_keeps_its_format_or_takes_the_one_asked_for() {
    let (photo, _) = serve(Counted::default(), HALVES_JPEG.to_vec(), width_2()).await;
    let photo = photo.unwrap();
    assert_eq!(
        (photo.content_type.as_str(), photo.inline, photo.transform),
        ("image/jpeg", true, Some("applied"))
    );
    let webp = asked(&[("width", "320"), ("format", "webp"), ("quality", "7")]);
    let (out, store) = serve(Counted::default(), HALVES_JPEG.to_vec(), webp).await;
    let out = out.unwrap();
    assert_eq!(out.content_type, "image/webp");
    let Content::Held(bytes) = out.content else {
        panic!("a WebP copy is held")
    };
    assert_eq!(
        codecs::decode(&bytes, "image/webp").map(|p| (p.width, p.height)),
        Ok((320, 200))
    );
    let kept = store
        .held
        .get("key1.w320-h--cover-c-.webp", u64::MAX)
        .await
        .unwrap();
    assert_eq!(
        kept,
        Some(bytes),
        "the copy is kept under a key that names its format, without the quality a WebP does not have"
    );
}

/// The tag, the bytes and the type of the copy of `bytes` for this query.
async fn copy_of(bytes: &[u8], q: &[(&str, &str)]) -> (String, Vec<u8>, String) {
    let (out, _) = serve(Counted::default(), bytes.to_vec(), asked(q)).await;
    let out = out.unwrap();
    assert_eq!(out.transform, Some("applied"), "{q:?}");
    let Content::Held(copy) = out.content else {
        panic!("{q:?}: a copy is held")
    };
    (out.etag, copy, out.content_type)
}

/// Issue #287: one copy for each picture that differs, a format alone is a transform, and a copy keeps the colours of its original.
#[tokio::test]
async fn equal_pictures_share_a_copy_a_format_alone_makes_one_and_a_copy_keeps_the_colour_profile()
{
    let default = copy_of(HALVES_JPEG, &[("width", "20")]).await;
    let named = copy_of(HALVES_JPEG, &[("width", "20"), ("quality", "80")]).await;
    let low = copy_of(HALVES_JPEG, &[("width", "20"), ("quality", "10")]).await;
    assert_eq!(default, named, "80 is the default");
    assert_ne!(default.0, low.0);
    let (_, webp, kind) = copy_of(SIDEWAYS_JPEG, &[("format", "webp")]).await;
    assert_eq!(kind, "image/webp");
    let size = codecs::decode(&webp, &kind).map(|p| (p.width, p.height));
    assert_eq!(size, Ok((64, 40)), "upright, at its own size");
    let icc = |bytes: &[u8], kind: &str| codecs::of_type(kind).and_then(|c| c.profile(bytes));
    let original = icc(SIDEWAYS_JPEG, "image/jpeg");
    assert!(original.is_some());
    assert_eq!(icc(&webp, &kind), original);
}

/// Issue #287: an animated PNG stays an animation. The closest test, `a_png_jpeg_or_webp_is_resized_and_only_a_picture_is_shown_inline_or_told_it_was_not_resized`
/// in `serve_tests.rs`, serves an animated WebP; its file has no room for the PNG under 300 lines.
#[tokio::test]
async fn an_animated_png_is_sent_as_it_is_and_a_still_one_is_resized() {
    let moving = MOVING_PNG.to_vec();
    let (out, store) = serve(Counted::default(), moving.clone(), width_2()).await;
    let out = out.unwrap();
    assert_eq!(
        (out.content_type.as_str(), out.transform),
        ("image/png", Some("unsupported"))
    );
    assert!(matches!(out.content, Content::Kept { size, .. } if size == moving.len() as u64));
    assert_eq!(
        store.held.get("key1", u64::MAX).await.unwrap(),
        Some(moving)
    );
    assert_eq!(store.whole_reads.load(Ordering::SeqCst), 0);
    let still = copy_of(&png(4, 2), &[("width", "2")]).await;
    assert_eq!(still.2, "image/png");
}

/// Issue #287: `format=auto` never fails because of a format the caller did not name. The closest test,
/// `auto_answers_webp_to_a_browser_that_accepts_it_unless_the_lossless_copy_would_be_larger` (codecs_tests.rs), only picks codecs and writes nothing.
#[tokio::test]
async fn auto_keeps_a_png_that_a_webp_cannot_hold_as_a_png() {
    let auto = |q: &[(&str, &str)]| {
        let t = asked(&[&[("format", "auto")], q].concat());
        t.map(|t| t.accepting("image/webp"))
    };
    let wide = png(16_385, 2);
    let (whole, _) = serve(Counted::default(), wide.clone(), auto(&[])).await;
    let whole = whole.unwrap();
    assert_eq!(
        (whole.content_type.as_str(), whole.transform),
        ("image/png", None),
        "the original"
    );
    for (crop, kind) in [("0,0,16385,1", "image/png"), ("0,0,16384,1", "image/webp")] {
        let (out, _) = serve(Counted::default(), wide.clone(), auto(&[("crop", crop)])).await;
        let out = out.unwrap();
        assert_eq!(
            (out.content_type.as_str(), out.transform),
            (kind, Some("applied")),
            "{crop}"
        );
    }
    let named = asked(&[("format", "webp")]);
    let (refused, _) = serve(Counted::default(), wide, named).await;
    assert!(
        matches!(refused, Err(ApiError::InvalidQuery(_))),
        "the caller named it"
    );
}
