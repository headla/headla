//! JPEG and WebP transforms through the API (issue #287): a JPEG another program wrote is read back resized as a WebP, from the copy kept on the
//! second request; `format=auto` follows the browser's `Accept` header and each answer has its own copy. A new file: the closest test,
//! `resized_copies` in files.rs, resizes the PNG of that test's upload; files.rs has no room under 300 lines for an upload of its own.

mod common;

use common::uploads::{get_asset, held, upload, with_memory_store};
use common::{access_token, Services};
use headla::libs::core::files::sniff;
use headla::libs::core::SettingsPatch;
use headla_services::files::codecs;
use headla_services::files::storage::{Memory, Storage};
use headla_testkit::pictures::{
    extended_webp, geotagged, plain_jpeg, striped, HALVES_JPEG, LARGE_WEBP,
};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::json;

/// The type the bytes are, and the size of the picture they hold.
fn picture(bytes: &[u8]) -> (&'static str, (u32, u32)) {
    let kind = sniff(bytes).map_or("none", |s| s.content_type);
    let size = codecs::decode(bytes, kind).map_or((0, 0), |p| (p.width, p.height));
    (kind, size)
}

/// Done when: `?width=320&format=webp` of a JPEG answers a WebP 320 pixels across, and the second request is answered from the kept copy.
async fn webp_of_a_jpeg(s: &Services, store: &Memory, admin: &str, id: i64) {
    let path = format!("/assets/{id}?width=320&format=webp");
    let first = get_asset(s, Some(admin), &path, &[]).await;
    assert_eq!(first.status, 200);
    assert_eq!(first.header("content-type"), "image/webp");
    assert_eq!(first.header("x-headla-transform"), "applied");
    assert_eq!(picture(&first.bytes), ("image/webp", (320, 200)));
    let copies: Vec<String> = held(store)
        .await
        .into_iter()
        .filter(|k| k.ends_with(".webp"))
        .collect();
    assert_eq!(
        copies.len(),
        1,
        "one copy, named for its format: {copies:?}"
    );
    let second = get_asset(s, Some(admin), &path, &[]).await;
    assert_eq!(
        (&second.bytes, second.header("etag")),
        (&first.bytes, first.header("etag"))
    );
    // The kept copy is what the second request reads: a copy changed in the store is what comes back.
    store.put(&copies[0], b"kept".to_vec()).await.unwrap();
    let third = get_asset(s, Some(admin), &path, &[]).await;
    assert_eq!(third.bytes, b"kept");
}

/// `format=auto` of the PNG `png`: WebP for a browser that accepts it, the picture's own format for one that does not, each with its own copy
/// and tag; the answer says it depends on `Accept`. The JPEG `id` stays a JPEG for both (a WebP copy, written without loss, is larger).
async fn auto(s: &Services, admin: &str, id: i64, png: i64) {
    let path = format!("/assets/{png}?width=4&format=auto");
    let browser = [("accept", "image/avif,image/webp,*/*;q=0.8")];
    let webp = get_asset(s, Some(admin), &path, &browser).await;
    assert_eq!(picture(&webp.bytes), ("image/webp", (4, 2)));
    assert!(
        webp.header("vary").contains("Accept"),
        "{}",
        webp.header("vary")
    );
    let plain = get_asset(s, Some(admin), &path, &[("accept", "image/*,*/*")]).await;
    assert_eq!(picture(&plain.bytes), ("image/png", (4, 2)));
    assert_ne!(webp.header("etag"), plain.header("etag"));
    let path = format!("/assets/{id}?width=160&format=auto");
    let photo = get_asset(s, Some(admin), &path, &browser).await;
    assert_eq!(picture(&photo.bytes), ("image/jpeg", (160, 100)));
}

/// A JPEG keeps its format when none is asked for, at the quality asked for; a format alone changes it at its own size; what is not known is
/// refused, also without a size.
async fn quality_and_format(s: &Services, admin: &str, id: i64) {
    let whole = get_asset(s, Some(admin), &format!("/assets/{id}?format=webp"), &[]).await;
    assert_eq!(picture(&whole.bytes), ("image/webp", (640, 400)));
    assert_eq!(whole.header("x-headla-transform"), "applied");
    let low = get_asset(
        s,
        Some(admin),
        &format!("/assets/{id}?width=320&quality=10"),
        &[],
    )
    .await;
    let high = get_asset(
        s,
        Some(admin),
        &format!("/assets/{id}?width=320&quality=95"),
        &[],
    )
    .await;
    assert_eq!(picture(&low.bytes), ("image/jpeg", (320, 200)));
    assert!(low.bytes.len() < high.bytes.len());
    for bad in [
        "format=gif",
        "width=10&format=gif",
        "width=10&quality=0",
        "width=10&quality=101",
    ] {
        let refused = get_asset(s, Some(admin), &format!("/assets/{id}?{bad}"), &[]).await;
        assert_eq!(refused.status, 400, "{bad}");
    }
}

/// A format alone that settles on the format the picture `id` has already (each of `cases`: the query and the `Accept` header) sends the
/// bytes that were uploaded, as without a transform, and keeps no copy. The same bytes have the same tag.
async fn own_format(
    (s, store): (&Services, &Memory),
    admin: &str,
    (id, original): (i64, &[u8]),
    cases: &[(&str, &str)],
) {
    let before = held(store).await;
    let path = format!("/assets/{id}");
    let plain = get_asset(s, Some(admin), &path, &[]).await;
    for (query, accept) in cases {
        let path = format!("{path}?{query}");
        let got = get_asset(s, Some(admin), &path, &[("accept", accept)]).await;
        assert_eq!(got.status, 200, "{query}");
        assert!(got.bytes == original, "{query}: not the original bytes");
        for header in ["etag", "content-type", "x-headla-transform"] {
            assert_eq!(
                got.header(header),
                plain.header(header),
                "{query}: {header}"
            );
        }
    }
    assert_eq!(held(store).await, before, "{cases:?}: no copy is kept");
}

/// A quality asked for is a change to a JPEG: it is written again at its own size, a lower quality in fewer bytes.
async fn own_format_at_a_quality(s: &Services, admin: &str, id: i64) {
    let mut sizes = vec![];
    for quality in [10, 95] {
        let path = format!("/assets/{id}?format=jpeg&quality={quality}");
        let got = get_asset(s, Some(admin), &path, &[]).await;
        assert_eq!(picture(&got.bytes), ("image/jpeg", (640, 400)));
        assert_eq!(got.header("x-headla-transform"), "applied");
        sizes.push(got.bytes.len());
    }
    assert!(sizes[0] < sizes[1], "{sizes:?}");
}

/// Issue #1072: a photo of a common phone (48 megapixels) gets a smaller copy, a small part of the bytes of the original.
async fn photo_of_a_phone(s: &Services, admin: &str) {
    let photo = plain_jpeg(8064, 6048);
    let up = upload(s, admin, "phone.jpg", &photo).await;
    let id = up.json()["data"]["id"].as_i64().unwrap();
    let small = get_asset(s, Some(admin), &format!("/assets/{id}?width=640"), &[]).await;
    assert_eq!(small.header("x-headla-transform"), "applied");
    assert_eq!(picture(&small.bytes), ("image/jpeg", (640, 480)));
    assert!(small.bytes.len() * 10 < photo.len());
}

/// A picture of more than 52 million pixels is not resized (415), and is sent as it is without a size: what the admin falls back to. A
/// format alone that is its own needs no reading, so it is sent as it is too.
async fn too_large_to_resize(s: &Services, store: &Memory, admin: &str) {
    let up = upload(s, admin, "large.webp", LARGE_WEBP).await;
    let id = up.json()["data"]["id"].as_i64().unwrap();
    let path = format!("/assets/{id}");
    let refused = get_asset(s, Some(admin), &format!("{path}?width=240"), &[]).await;
    assert_eq!(refused.status, 415);
    let whole = get_asset(s, Some(admin), &path, &[]).await;
    assert_eq!((whole.status, whole.bytes.as_slice()), (200, LARGE_WEBP));
    let cases = [("format=auto", "*/*"), ("format=webp", "*/*")];
    own_format((s, store), admin, (id, LARGE_WEBP), &cases).await;
    // The same frame in a file whose header says 10 by 10 pixels.
    let hidden = extended_webp(0, (10, 10), &[(b"VP8L", &LARGE_WEBP[20..2091])]);
    let up = upload(s, admin, "hidden.webp", &hidden).await;
    let id = up.json()["data"]["id"].as_i64().unwrap();
    let refused = get_asset(s, Some(admin), &format!("/assets/{id}?width=5"), &[]).await;
    assert_eq!(refused.status, 415);
    let why = refused.json().to_string();
    assert!(why.contains("another size"), "{why}");
}

/// Issue #1515: whoever may read a photo reads neither the place nor the device it was taken with, and its item tells of the bytes that are kept.
/// With the setting on, the file is the one that was sent.
async fn camera_data(s: &Services, admin: &str) {
    let me = s.auth.authenticate(Some(admin), None).await.unwrap();
    for (media, photo) in geotagged::all() {
        for (keep, stored) in [(false, &photo.kept), (true, &photo.sent)] {
            let patch = json!({"keep_camera_data": keep});
            let patch = SettingsPatch::from_json(&patch).unwrap();
            s.settings.update(&patch, &me).await.unwrap();
            let up = upload(s, admin, "holiday", &photo.sent).await.json();
            assert_eq!(up["data"]["type"], media);
            assert_eq!(up["data"]["size"], stored.len(), "{media} {keep}");
            let path = format!("/assets/{}", up["data"]["id"]);
            let got = get_asset(s, Some(admin), &path, &[]).await;
            assert!(got.bytes == *stored, "{media} {keep}: other bytes");
        }
    }
    let off = SettingsPatch::from_json(&json!({"keep_camera_data": false})).unwrap();
    s.settings.update(&off, &me).await.unwrap();
}

#[tokio::test]
async fn a_jpeg_is_read_back_as_a_webp_of_the_width_asked_for_from_the_kept_copy() {
    with_env(true, |env| async move {
        let (s, store) = with_memory_store(&env);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let up = upload(&s, &admin, "halves.jpg", HALVES_JPEG).await;
        assert_eq!(up.status, 200, "{:?}", up.json());
        assert_eq!(up.json()["data"]["type"], "image/jpeg");
        let id = up.json()["data"]["id"].as_i64().unwrap();
        webp_of_a_jpeg(&s, &store, &admin, id).await;
        let png = upload(&s, &admin, "striped.png", &striped()).await;
        let png = png.json()["data"]["id"].as_i64().unwrap();
        auto(&s, &admin, id, png).await;
        quality_and_format(&s, &admin, id).await;
        let jpeg = [("format=auto", "image/webp"), ("format=jpeg", "*/*")];
        own_format((&s, &store), &admin, (id, HALVES_JPEG), &jpeg).await;
        let kept = [("format=auto", "image/*,*/*"), ("format=png", "image/webp")];
        own_format((&s, &store), &admin, (png, &striped()), &kept).await;
        own_format_at_a_quality(&s, &admin, id).await;
        photo_of_a_phone(&s, &admin).await;
        too_large_to_resize(&s, &store, &admin).await;
        camera_data(&s, &admin).await;
    })
    .await;
}
