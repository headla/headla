//! Tests of the picture codecs (issue #287): the registry, which codecs a transform takes, and the codecs on pictures another program wrote.
//! A new file: the closest tests, `png_tests.rs` in headla-core, read Headla's own PNG reader; the JPEG and WebP codecs live in this crate
//! (headla-core is also built for the admin and carries no codec), so those tests cannot reach them.

use super::*;
use headla_core::files::png;
use headla_core::files::{profile, served_types, transform, Transform};
use headla_testkit::pictures::{HALVES_JPEG, HALVES_WEBP, MOVING_PNG, MOVING_WEBP, SIDEWAYS_JPEG};

#[path = "codecs_sizes_tests.rs"]
mod sizes;

const RED: [u8; 3] = [220, 40, 40];
const BLUE: [u8; 3] = [40, 60, 220];

/// The colour at (x, y) is within a few steps of `want` (JPEG and lossy WebP change colours a little).
fn near(img: &Image, (x, y): (u32, u32), want: [u8; 3]) -> bool {
    let at = ((y * img.width + x) * 4) as usize;
    let got = &img.rgba[at..at + 3];
    got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 16) && img.rgba[at + 3] == 255
}

fn halves(img: &Image) -> bool {
    let (w, h) = (img.width, img.height);
    near(img, (w / 6, h / 2), RED) && near(img, (w - w / 6, h / 2), BLUE)
}

fn asked(q: &[(&str, &str)]) -> Transform {
    let pairs: Vec<(String, String)> = q
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Transform::parse(&pairs).unwrap().unwrap()
}

fn width(n: &str) -> Transform {
    asked(&[("width", n)])
}

fn encode(img: &Image, media: &str, quality: Option<u8>) -> Result<Vec<u8>, String> {
    of_type(media).ok_or("no codec")?.encode(img, None, quality)
}

/// The ids of the codecs a transform takes: (reader, writer).
fn ids(t: &Transform, from: &str) -> Result<Option<(&'static str, &'static str)>, String> {
    Ok(pair(t, from, (640, 400))?.map(|(r, w)| (r.id(), w.id())))
}

#[test]
fn the_codecs_are_png_jpeg_and_webp_and_a_transform_takes_the_format_asked_for() {
    assert_eq!(builtin().ids().collect::<Vec<_>>(), ["png", "jpeg", "webp"]);
    // A copy is sent in the type of its codec, so the API document has to list it (issue #1242).
    let listed = |c: &&dyn PictureCodec| served_types().any(|t| t == c.media_type());
    assert!(builtin().all().iter().all(listed));
    let jpeg = "image/jpeg";
    assert_eq!(
        ids(&width("10"), jpeg),
        Ok(Some(("jpeg", "jpeg"))),
        "its own format"
    );
    let webp = asked(&[("width", "10"), ("format", "webp")]);
    assert_eq!(ids(&webp, jpeg), Ok(Some(("jpeg", "webp"))));
    assert_eq!(ids(&webp, "image/gif"), Ok(None), "a GIF is sent as it is");
    let unknown = asked(&[("width", "10"), ("format", "gif")]);
    assert_eq!(
        ids(&unknown, jpeg),
        Err("format has to be png, jpeg, webp or auto.".into())
    );
    assert!(
        ids(&unknown, "image/gif").is_err(),
        "refused whatever the picture is"
    );
}

#[test]
fn auto_answers_webp_to_a_browser_that_accepts_it_unless_the_lossless_copy_would_be_larger() {
    let auto = asked(&[("width", "10"), ("format", "auto")]);
    let browser = auto.clone().accepting("image/avif,image/webp,*/*;q=0.8");
    assert_eq!(ids(&browser, "image/png"), Ok(Some(("png", "webp"))));
    assert_eq!(
        ids(&browser, "image/jpeg"),
        Ok(Some(("jpeg", "jpeg"))),
        "a photo written without loss is larger than its JPEG copy"
    );
    assert_eq!(
        ids(&auto.clone().accepting("image/*,*/*"), "image/png"),
        Ok(Some(("png", "png")))
    );
    assert_eq!(
        ids(&auto, "image/jpeg"),
        Ok(Some(("jpeg", "jpeg"))),
        "no header"
    );
    let png = asked(&[("width", "10"), ("format", "png")]).accepting("image/webp");
    assert_eq!(
        ids(&png, "image/jpeg"),
        Ok(Some(("jpeg", "png"))),
        "a named format wins"
    );
    let png_too = auto.clone().accepting("image/png,image/webp");
    assert_eq!(
        ids(&png_too, "image/png"),
        Ok(Some(("png", "webp"))),
        "PNG is no format auto answers of its own accord"
    );
    let of = |t: &Transform, size| pair(t, "image/png", size).unwrap().unwrap().1.id();
    let whole = asked(&[("format", "auto")]).accepting("image/webp");
    for (size, holds) in [
        ((16_384, 9), "webp"),
        ((16_385, 9), "png"),
        ((9, 16_385), "png"),
    ] {
        assert_eq!(
            of(&whole, size),
            holds,
            "{size:?}: a WebP side has at most 16,384"
        );
    }
    assert_eq!(of(&browser, (16_385, 9)), "webp", "10 pixels across");
}

#[test]
fn only_the_own_format_without_a_size_a_crop_or_a_quality_it_has_changes_nothing() {
    let same = |from: &str, q: &[(&str, &str)]| {
        let t = asked(q);
        let (reader, writer) = pair(&t, from, (640, 400)).unwrap().unwrap();
        changes_nothing(&t, reader, writer)
    };
    let (jpeg, own) = ("image/jpeg", ("format", "jpeg"));
    assert!(same(jpeg, &[own]) && same(jpeg, &[("format", "auto")]));
    assert!(same(jpeg, &[own, ("fit", "inside")]), "nothing to fit");
    assert!(!same(jpeg, &[("format", "png")]));
    let changes = [("width", "9"), ("height", "9"), ("crop", "0,0,9,9")];
    for change in changes.into_iter().chain([("quality", "80")]) {
        assert!(!same(jpeg, &[own, change]), "{change:?}");
    }
    let quality = ("quality", "10");
    for kind in ["png", "webp"] {
        let q = [("format", kind), quality];
        assert!(same(&format!("image/{kind}"), &q), "{kind} has no quality");
    }
}

#[test]
fn a_recorded_jpeg_and_webp_are_read_with_their_size_and_colours() {
    for (bytes, kind) in [(HALVES_JPEG, "image/jpeg"), (HALVES_WEBP, "image/webp")] {
        let img = decode(bytes, kind).unwrap();
        assert_eq!((img.width, img.height), (640, 400), "{kind}");
        assert_eq!(img.rgba.len(), 640 * 400 * 4);
        assert!(halves(&img), "{kind}: the halves keep their colours");
    }
}

#[test]
fn a_resized_picture_is_written_in_each_format_and_reads_back_at_the_size_asked_for() {
    let img = decode(HALVES_JPEG, "image/jpeg").unwrap();
    let small = transform::apply(img, &width("320")).unwrap();
    for kind in ["image/png", "image/jpeg", "image/webp"] {
        let bytes = encode(&small, kind, None).unwrap();
        assert_eq!(
            headla_core::files::sniff(&bytes).unwrap().content_type,
            kind
        );
        let back = decode(&bytes, kind).unwrap();
        assert_eq!((back.width, back.height), (320, 200), "{kind}");
        assert!(halves(&back), "{kind}");
    }
}

#[test]
fn a_lower_jpeg_quality_gives_fewer_bytes_and_a_see_through_pixel_becomes_white() {
    let img = decode(HALVES_WEBP, "image/webp").unwrap();
    let low = encode(&img, "image/jpeg", Some(10)).unwrap();
    let high = encode(&img, "image/jpeg", Some(95)).unwrap();
    assert!(low.len() < high.len(), "{} < {}", low.len(), high.len());
    let clear = Image {
        width: 8,
        height: 8,
        rgba: [0, 0, 0, 0].repeat(64),
    };
    let white = decode(&encode(&clear, "image/jpeg", None).unwrap(), "image/jpeg").unwrap();
    assert!(near(&white, (4, 4), [255, 255, 255]));
    assert!(encode(&clear, "image/gif", None).is_err());
    assert!(decode(png::encode(&clear).as_slice(), "image/gif").is_err());
}

#[test]
fn a_jpeg_stored_sideways_is_read_upright_and_a_crop_is_of_the_upright_picture() {
    let img = decode(SIDEWAYS_JPEG, "image/jpeg").unwrap();
    assert_eq!((img.width, img.height), (64, 40));
    assert!(halves(&img), "red at the left, blue at the right");
    let right = transform::apply(img, &asked(&[("crop", "40,0,20,40")])).unwrap();
    assert!(near(&right, (10, 20), BLUE));
}

#[test]
fn a_copy_in_each_format_carries_the_colour_profile_of_its_original() {
    let img = decode(SIDEWAYS_JPEG, "image/jpeg").unwrap();
    let profile = of_type("image/jpeg").unwrap().profile(SIDEWAYS_JPEG);
    let icc = profile.expect("the recorded picture has a profile");
    assert!(icc.len() == 588 && profile::fits(&icc));
    for codec in builtin().all() {
        let copy = codec.encode(&img, Some(&icc), None).unwrap();
        assert_eq!(codec.profile(&copy).as_ref(), Some(&icc), "{}", codec.id());
        let plain = codec.encode(&img, None, None).unwrap();
        assert_eq!(codec.profile(&plain), None, "{}", codec.id());
        assert_eq!(codec.profile(b"not a picture"), None, "{}", codec.id());
    }
}

#[test]
fn an_animation_is_told_from_a_still_picture_and_only_jpeg_has_a_quality() {
    let webp = of_type("image/webp").unwrap();
    assert!(webp.moves(MOVING_WEBP) && !webp.moves(HALVES_WEBP) && !webp.moves(b"RIFF"));
    let png = of_type("image/png").unwrap();
    let still = png.encode(&decode(HALVES_WEBP, "image/webp").unwrap(), None, None);
    assert!(png.moves(MOVING_PNG) && !png.moves(&still.unwrap()) && !png.moves(b"\x89PNG"));
    let with_profile = webp.encode(
        &decode(SIDEWAYS_JPEG, "image/jpeg").unwrap(),
        of_type("image/jpeg")
            .unwrap()
            .profile(SIDEWAYS_JPEG)
            .as_deref(),
        None,
    );
    assert!(
        !webp.moves(&with_profile.unwrap()),
        "a still picture with the same extended header"
    );
    let written: Vec<_> = builtin()
        .all()
        .iter()
        .map(|c| (c.id(), c.quality(None), c.quality(Some(30))))
        .collect();
    assert_eq!(
        written,
        [
            ("png", None, None),
            ("jpeg", Some(80), Some(30)),
            ("webp", None, None)
        ]
    );
}

#[test]
fn a_picture_too_wide_for_a_format_is_an_error_and_not_a_panic() {
    let wide = |width: u32| Image {
        width,
        height: 1,
        rgba: vec![255; width as usize * 4],
    };
    assert!(encode(&wide(16_385), "image/webp", None).is_err());
    assert!(encode(&wide(65_536), "image/jpeg", None).is_err());
}
