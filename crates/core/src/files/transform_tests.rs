//! Tests of the transforms of a picture: the query that asks for them, their sizes and the pixels they give.

use super::*;
use crate::files::format::accepts;
use crate::items::pairs;

fn image(w: u32, h: u32) -> Image {
    // Red grows to the right, green grows downwards.
    let rgba = (0..w * h)
        .flat_map(|i| {
            [
                (i % w * 255 / w.max(1)) as u8,
                (i / w * 255 / h.max(1)) as u8,
                0,
                255,
            ]
        })
        .collect();
    Image {
        width: w,
        height: h,
        rgba,
    }
}

fn t(q: &[(&str, &str)]) -> Transform {
    Transform::parse(&pairs(q)).unwrap().unwrap()
}

fn size(t: &Transform, w: u32, h: u32) -> (u32, u32) {
    let out = apply(image(w, h), t).unwrap();
    (out.width, out.height)
}

#[test]
fn a_query_without_a_size_a_crop_or_a_format_asks_for_no_transform() {
    assert_eq!(Transform::parse(&[]).unwrap(), None);
    assert_eq!(
        Transform::parse(&pairs(&[
            ("fit", "contain"),
            ("quality", "50"),
            ("other", "x")
        ]))
        .unwrap(),
        None
    );
    let sized = t(&[("width", "320"), ("fit", "inside")]);
    assert_eq!(
        (sized.width, sized.height, sized.fit),
        (Some(320), None, Fit::Inside)
    );
    let format = t(&[("format", "webp")]);
    assert_eq!(
        (format.format.as_deref(), format.width),
        (Some("webp"), None)
    );
}

#[test]
fn without_a_size_the_picture_keeps_its_own_even_above_the_largest_side_that_can_be_asked_for() {
    assert_eq!(size(&t(&[("format", "webp")]), 5000, 2), (5000, 2));
    assert_eq!(size(&t(&[("crop", "0,0,4500,1")]), 5000, 2), (4500, 1));
}

#[test]
fn numbers_that_are_not_sizes_and_names_that_are_not_known_are_refused_with_a_reason() {
    for (key, value) in [
        ("width", "0"),
        ("width", "-3"),
        ("width", "9999"),
        ("height", "x"),
        ("width", "1.5"),
        ("width", ""),
    ] {
        let e = Transform::parse(&pairs(&[(key, value)])).unwrap_err();
        assert!(e.starts_with(key), "{key}={value}: {e}");
    }
    assert!(Transform::parse(&pairs(&[("fit", "stretch")]))
        .unwrap_err()
        .contains("fit"));
    for (key, value) in [
        ("format", "JPEG"),
        ("format", "image/webp"),
        ("format", ""),
        ("quality", "0"),
        ("quality", "101"),
        ("quality", "high"),
    ] {
        let e = Transform::parse(&pairs(&[("width", "10"), (key, value)])).unwrap_err();
        assert!(e.starts_with(key), "{key}={value}: {e}");
    }
    for bad in ["1,2,3", "1,2,0,4", "a,b,c,d", "1,2,3,4,5", ""] {
        assert!(
            Transform::parse(&pairs(&[("crop", bad)]))
                .unwrap_err()
                .contains("crop"),
            "{bad}"
        );
    }
}

#[test]
fn the_same_transform_has_the_same_key_and_another_has_another() {
    let a = t(&[("width", "100"), ("height", "50")]);
    let b = t(&[("height", "50"), ("width", "100")]);
    let c = t(&[("width", "100"), ("height", "50"), ("fit", "contain")]);
    assert_eq!(a.key(), b.key());
    assert_ne!(a.key(), c.key());
    assert_eq!(a.key(), "w100-h50-cover-c-");
    // The quality changes the bytes of a JPEG, so it is part of the key; the format is not, the copy's name ends with it.
    let q = t(&[("width", "100"), ("height", "50"), ("quality", "60")]);
    assert_eq!(q.key(), "w100-h50-cover-c--q60");
}

#[test]
fn the_format_is_kept_by_name_with_the_accept_header_and_the_quality() {
    // Which names are known is the codec registry's to say (headla-services); here only the spelling is checked.
    let asked = t(&[("width", "10"), ("format", "webp"), ("quality", "75")]);
    assert_eq!(
        (asked.format.as_deref(), asked.quality),
        (Some("webp"), Some(75))
    );
    assert_eq!(
        t(&[("width", "10")]).format,
        None,
        "the picture's own format"
    );
    assert_eq!(
        t(&[("width", "10"), ("format", "gif")]).format.as_deref(),
        Some("gif")
    );
    let auto = t(&[("width", "10"), ("format", "auto")]).accepting("image/webp");
    assert_eq!(
        (auto.format.as_deref(), auto.accept.as_str()),
        (Some("auto"), "image/webp")
    );
    assert_eq!(
        auto.key(),
        t(&[("width", "10")]).key(),
        "the header is not part of the key"
    );
}

#[test]
fn a_browser_accepts_a_type_only_when_its_accept_header_names_that_type() {
    let webp = "image/webp";
    assert!(accepts("text/html,image/avif,image/webp,*/*;q=0.8", webp));
    assert!(accepts("image/*;q=0.1, image/webp;q=0.5", webp));
    assert!(
        !accepts("image/*;q=0.8", webp),
        "an older browser sends the family and cannot draw a WebP"
    );
    assert!(
        !accepts("image/webp;q=0, image/*", webp),
        "a type refused by name stays refused"
    );
    assert!(accepts("IMAGE/WEBP", webp));
    assert!(!accepts("image/webp;q=0", webp));
    assert!(
        !accepts("image/png,*/*;q=0.8", webp),
        "*/* alone is not a promise"
    );
    assert!(!accepts("", webp));
    assert!(!accepts("image/webpx", webp));
}

#[test]
fn one_side_keeps_the_proportions_and_cover_fills_both() {
    assert_eq!(size(&t(&[("width", "100")]), 400, 200), (100, 50));
    assert_eq!(size(&t(&[("height", "100")]), 400, 200), (200, 100));
    assert_eq!(
        size(&t(&[("width", "60"), ("height", "60")]), 400, 200),
        (60, 60),
        "cover fills both"
    );
    assert_eq!(
        size(
            &t(&[("width", "60"), ("height", "60"), ("fit", "contain")]),
            400,
            200
        ),
        (60, 30)
    );
    assert_eq!(
        size(&t(&[("width", "800"), ("fit", "contain")]), 400, 200),
        (800, 400),
        "contain may enlarge"
    );
    assert_eq!(
        size(&t(&[("width", "800"), ("fit", "inside")]), 400, 200),
        (400, 200),
        "inside never does"
    );
}

#[test]
fn cover_keeps_the_middle_of_the_picture() {
    // A 4x2 picture cut to a 2x2 square keeps the two middle columns.
    let out = apply(image(4, 2), &t(&[("width", "2"), ("height", "2")])).unwrap();
    assert_eq!((out.width, out.height), (2, 2));
    let reds: Vec<u8> = out.rgba.chunks(4).map(|p| p[0]).collect();
    assert_eq!(reds, [63, 127, 63, 127]);
}

#[test]
fn a_crop_is_taken_first_and_must_be_inside_the_picture() {
    let out = apply(image(4, 2), &t(&[("crop", "2,0,2,2"), ("width", "2")])).unwrap();
    assert_eq!((out.width, out.height), (2, 2));
    assert_eq!(
        out.rgba[0], 127,
        "the first column of the part is the third of the picture"
    );
    // The rows of a part from the middle, and nothing of the rest is held (issue #1191).
    let part = apply(image(5, 4), &t(&[("crop", "1,2,3,2")])).unwrap();
    let red_green: Vec<[u8; 2]> = part.rgba.chunks(4).map(|p| [p[0], p[1]]).collect();
    let row = |green| [51, 102, 153].map(|red| [red, green]);
    assert_eq!(red_green, [row(127), row(191)].concat());
    assert_eq!(part.rgba.capacity(), 24);
    assert!(apply(image(4, 2), &t(&[("crop", "3,0,2,2")]))
        .unwrap_err()
        .contains("outside"));
    assert!(
        apply(image(4, 2), &t(&[("crop", "4294967295,0,2,2")])).is_err(),
        "a crop that would wrap is refused"
    );
}

#[test]
fn a_picture_shrunk_a_lot_is_averaged_and_one_colour_stays_that_colour() {
    let flat = Image {
        width: 64,
        height: 64,
        rgba: [10, 120, 230, 255].repeat(64 * 64),
    };
    let out = apply(flat, &t(&[("width", "5")])).unwrap();
    assert_eq!((out.width, out.height), (5, 5));
    assert!(out.rgba.chunks(4).all(|p| p == [10, 120, 230, 255]));
    // Two columns, black and white, shrunk to one: gray.
    let two = Image {
        width: 2,
        height: 1,
        rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
    };
    let gray = apply(two, &t(&[("width", "1")])).unwrap();
    assert_eq!(&gray.rgba[..3], [127, 127, 127]);
    // A tall white line, black in its two middle rows only: the average of all its rows.
    let mut tall = Image {
        width: 1,
        height: 100,
        rgba: vec![255; 400],
    };
    tall.rgba[49 * 4..51 * 4].fill(0);
    let light = apply(tall, &t(&[("height", "1")])).unwrap();
    assert_eq!(light.rgba, [249; 4]);
}

#[test]
fn a_one_pixel_picture_can_be_enlarged_and_the_answer_is_never_empty() {
    let dot = Image {
        width: 1,
        height: 1,
        rgba: vec![9, 8, 7, 255],
    };
    let out = apply(dot, &t(&[("width", "3"), ("height", "2")])).unwrap();
    assert_eq!((out.width, out.height), (3, 2));
    assert!(out.rgba.chunks(4).all(|p| p == [9, 8, 7, 255]));
    let out = apply(image(1000, 2), &t(&[("width", "1")])).unwrap();
    assert_eq!((out.width, out.height), (1, 1));
}

/// The closest tests check `sizes` through the picture `apply` makes; this holds the size said before the picture is read to that picture.
#[test]
fn a_transform_says_the_size_of_the_picture_it_makes() {
    let img = Image {
        width: 40,
        height: 20,
        rgba: vec![255; 40 * 20 * 4],
    };
    for (q, size) in [
        (vec![("format", "png")], (40, 20)),
        (vec![("crop", "5,5,30,10")], (30, 10)),
        (vec![("width", "10")], (10, 5)),
        (vec![("height", "10")], (20, 10)),
        (vec![("crop", "0,0,30,10"), ("width", "15")], (15, 5)),
        (vec![("width", "8"), ("height", "8")], (8, 8)),
    ] {
        let pairs: Vec<_> = q
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let t = Transform::parse(&pairs).unwrap().unwrap();
        assert_eq!(t.size((40, 20)), size, "{q:?}");
        let made = apply(img.clone(), &t).unwrap();
        assert_eq!((made.width, made.height), size, "{q:?}");
    }
}
