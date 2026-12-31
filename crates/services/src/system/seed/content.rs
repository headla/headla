//! Demo items: three authors, six articles, each with a cover picture made for Headla, and the site settings.

use crate::files::Upload;
use crate::Services;
use headla_core::files::png::{encode, Image};
use headla_core::*;
use serde_json::{json, Value};

/// (status, title, slug, author, views, featured, published on, tags)
type Article = (
    &'static str,
    &'static str,
    &'static str,
    i64,
    i64,
    bool,
    &'static str,
    &'static [&'static str],
);

#[rustfmt::skip]
const ARTICLES: [Article; 6] = [
    ("published", "Getting started with headless content", "getting-started", 1, 1840, true, "2026-09-02T09:00:00Z", &["guide", "basics"]),
    ("published", "Modelling relations between collections", "modelling-relations", 2, 922, false, "2026-09-18T14:30:00Z", &["guide", "schema"]),
    ("draft", "Roles, grants and row policies", "roles-and-policies", 2, 0, false, "", &["security"]),
    ("published", "Release notes: autumn update", "release-notes-autumn", 3, 2310, true, "2026-10-05T08:15:00Z", &["news"]),
    ("archived", "Our old roadmap", "old-roadmap", 3, 77, false, "2025-12-01T10:00:00Z", &[]),
    ("draft", "Filtering and sorting items", "filtering-and-sorting", 1, 0, false, "", &["guide", "api"]),
];

/// The cover picture of article `n` (counted from 0): a soft diagonal gradient of a hue of its own, 48 by 27 pixels, about 5 KB.
/// Drawn by this code, so no picture from elsewhere is part of Headla.
fn cover(n: usize) -> Vec<u8> {
    const HUES: [[u32; 3]; 6] = [
        [64, 110, 220],
        [40, 160, 140],
        [220, 120, 60],
        [150, 80, 200],
        [120, 130, 140],
        [210, 80, 110],
    ];
    let base = HUES[n % HUES.len()];
    let (width, height) = (48u32, 27u32);
    let rgba = (0..width * height)
        .flat_map(|i| {
            // 0 at the top left, 255 at the bottom right: the picture fades from the hue to white.
            let fade = ((i % width) * 255 / width + (i / width) * 255 / height) / 2;
            let channel = |c: u32| (c + (255 - c) * fade / 255) as u8;
            [channel(base[0]), channel(base[1]), channel(base[2]), 255]
        })
        .collect();
    encode(&Image {
        width,
        height,
        rgba,
    })
}

/// Keep the cover of article `n` in the media library as the person `by`; the id of its file. A cover the project's file limits or its
/// storage refuse leaves the article without one (null, with a warning): the demo still starts, and no seed stops half way.
async fn upload_cover(s: &Services, n: usize, by: &str) -> Value {
    let up = Upload {
        filename: format!("cover-{}.png", n + 1),
        bytes: cover(n),
        title: Some(format!("Cover {}", n + 1)),
        ..Upload::default()
    };
    match s
        .files
        .upload(up, &Caller::system(Some(by.to_string())))
        .await
    {
        Ok(file) => file["id"].clone(),
        Err(e) => {
            tracing::warn!(error = %e, "the demo cover {} was not stored; the article has none", n + 1);
            Value::Null
        }
    }
}

/// `author_user` is the signed-in user who writes as the first author; `admin` uploads the covers.
pub(super) async fn create(
    s: &Services,
    sys: &Caller,
    author_user: &str,
    admin: &str,
) -> ApiResult<()> {
    let authors = [
        (
            "Mara Lindqvist",
            "mara@example.com",
            "Writes about design systems and type.",
            Some(author_user),
        ),
        (
            "Tomás Ferreira",
            "tomas@example.com",
            "Backend engineer, coffee enthusiast.",
            None,
        ),
        (
            "Petra Rowan",
            "petra@example.com",
            "Covers product news and releases.",
            None,
        ),
    ];
    for (n, e, b, u) in authors {
        let item = json!({"name": n, "email": e, "bio": b, "user_id": u});
        s.items.create("authors", &item, sys).await?;
    }
    for (n, (st, t, slug, a, v, f, d, tags)) in ARTICLES.into_iter().enumerate() {
        let picture = upload_cover(s, n, admin).await;
        let d = if d.is_empty() { Value::Null } else { json!(d) };
        let body =
            format!("# {t}\n\nSample body text for this **demo** article, written in *Markdown*.");
        let item = json!({"status": st, "title": t, "slug": slug, "author": a, "views": v, "featured": f,
                          "published_on": d, "tags": tags, "body": body, "cover": picture});
        s.items.create("articles", &item, sys).await?;
    }
    let settings = json!({"site_name": "Northwind Journal", "tagline": "Notes on building with content",
                          "contact_email": "hello@example.com"});
    s.items
        .create("site_settings", &settings, sys)
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::files::png::decode;

    #[test]
    fn every_cover_is_a_small_picture_of_its_own() {
        let all: Vec<Vec<u8>> = (0..ARTICLES.len()).map(cover).collect();
        for bytes in &all {
            assert!(bytes.len() < 8_000, "{} bytes", bytes.len());
            let picture = decode(bytes).expect("a picture");
            assert_eq!((picture.width, picture.height), (48, 27));
        }
        // The gradient, by corner and middle: the hue at the top left, then fading towards white (values worked out by hand).
        let pixel = |n: usize, x: usize, y: usize| {
            let p = decode(&all[n]).expect("a picture");
            p.rgba[(y * 48 + x) * 4..(y * 48 + x) * 4 + 4].to_vec()
        };
        for (x, y, want) in [
            (0, 0, [64, 110, 220, 255]),
            (47, 0, [156, 180, 237, 255]),
            (0, 26, [155, 179, 236, 255]),
            (47, 26, [249, 250, 253, 255]),
            (24, 13, [156, 180, 237, 255]),
            (5, 20, [144, 170, 234, 255]),
        ] {
            assert_eq!(pixel(0, x, y), want, "pixel {x},{y} of the first cover");
        }
        let mut unique = all.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len(), "each article has its own picture");
    }
}
