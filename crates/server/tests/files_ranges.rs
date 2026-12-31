//! Issue #289: a part of a file through `/assets/{id}`, and a file of 200 MiB sent a chunk at a time. The closest test, `files.rs`
//! (`a_picture_is_uploaded_used_by_an_item_and_read_back_resized`), is at the size limit of a file and its store cannot pretend to hold 200 MiB,
//! so the cases are here. A broken JPEG of 200 MiB shows that telling a file's type reads a small fixed part of it, whatever the upload limit.

mod common;

use axum::body::Body;
use axum::http::Request;
use common::pretending::{byte, Pretending, HUGE};
use common::uploads::{get_asset, held, picture, upload};
use common::{access_token, Services};
use headla::libs::core::files::Limits;
use headla_services::files::{CHUNK, SNIFF_MOST};
use headla_testkit::{with_env, ADMIN_PW};
use http_body_util::BodyExt;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tower::ServiceExt;

/// The status and the bytes of `/assets/{id}` with these headers.
async fn part(
    s: &Services,
    admin: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (u16, String, Vec<u8>) {
    let r = get_asset(s, Some(admin), path, headers).await;
    (r.status, r.header("content-range"), r.bytes)
}

/// A range in the middle, a suffix, an open range, two ranges and a range outside the file.
async fn ranges_of_a_picture(s: &Services, admin: &str, id: i64) {
    let (path, sent) = (format!("/assets/{id}"), picture());
    let size = sent.len();
    let range = |r: &'static str| [("range", r)];
    let middle = part(s, admin, &path, &range("bytes=2-5")).await;
    assert_eq!(
        middle,
        (206, format!("bytes 2-5/{size}"), sent[2..6].to_vec())
    );
    let suffix = part(s, admin, &path, &range("bytes=-4")).await;
    assert_eq!(
        suffix,
        (
            206,
            format!("bytes {}-{}/{size}", size - 4, size - 1),
            sent[size - 4..].to_vec()
        )
    );
    let open = part(s, admin, &path, &range("bytes=10-")).await;
    assert_eq!(
        open,
        (
            206,
            format!("bytes 10-{}/{size}", size - 1),
            sent[10..].to_vec()
        )
    );
    let two = part(s, admin, &path, &range("bytes=0-1,4-5")).await;
    assert_eq!(
        (two.0, two.1),
        (416, format!("bytes */{size}")),
        "two ranges are refused"
    );
    let problem: serde_json::Value = serde_json::from_slice(&two.2).unwrap_or_default();
    assert_eq!(
        problem["code"], "UNSERVABLE_RANGE",
        "with a problem that says why"
    );
    let outside = part(s, admin, &path, &[("range", &format!("bytes={size}-"))]).await;
    assert_eq!(outside.0, 416);
}

/// `If-Range` of this file and of another.
async fn if_range(s: &Services, admin: &str, id: i64) {
    let (path, sent) = (format!("/assets/{id}"), picture());
    let whole = get_asset(s, Some(admin), &path, &[]).await;
    assert_eq!(
        (whole.status, whole.header("accept-ranges")),
        (200, "bytes".into())
    );
    let etag = whole.header("etag");
    let same = part(
        s,
        admin,
        &path,
        &[("range", "bytes=0-3"), ("if-range", &etag)],
    )
    .await;
    assert_eq!(
        same.2,
        sent[..4].to_vec(),
        "If-Range names this file: the part"
    );
    let other = part(
        s,
        admin,
        &path,
        &[("range", "bytes=0-3"), ("if-range", "\"old\"")],
    )
    .await;
    assert_eq!(
        (other.0, other.2),
        (200, sent.clone()),
        "If-Range names another: all of it"
    );
    let unreadable = part(
        s,
        admin,
        &path,
        &[("range", "bytes=0-3"), ("if-range", "\"\u{e9}\u{ff}\"")],
    )
    .await;
    assert_eq!(
        (unreadable.0, unreadable.2),
        (200, sent.clone()),
        "If-Range of bytes above 0x7F: all of it"
    );
}

/// A range of a resized copy.
async fn range_of_a_copy(s: &Services, admin: &str, id: i64) {
    let path = format!("/assets/{id}");
    let range = |r: &'static str| [("range", r)];
    let copy = get_asset(s, Some(admin), &format!("{path}?width=4"), &[])
        .await
        .bytes;
    let resized = part(s, admin, &format!("{path}?width=4"), &range("bytes=-5")).await;
    let n = copy.len();
    assert_eq!(
        resized,
        (
            206,
            format!("bytes {}-{}/{n}", n - 5, n - 1),
            copy[n - 5..].to_vec()
        ),
        "a part of a resized copy"
    );
}

/// The whole file of 200 MiB, counted as it comes and never held: (status, length header, bytes, largest frame).
async fn streamed(s: &Services, admin: &str, path: &str) -> (u16, String, u64, usize) {
    let req = Request::builder()
        .uri(path)
        .header("Authorization", format!("Bearer {admin}"));
    let resp = headla::service(s.clone())
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let length = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let (status, mut body, mut total, mut largest) =
        (resp.status().as_u16(), resp.into_body(), 0, 0);
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame.unwrap().into_data() {
            (total, largest) = (total + data.len() as u64, largest.max(data.len()));
        }
    }
    (status, length, total, largest)
}

/// The file of 200 MiB is sent whole a chunk at a time, and a seek far into it reads only that part: the store is never read whole.
async fn a_file_of_200_mib(s: &Services, store: &Pretending, admin: &str, id: i64, key: String) {
    *store.huge.lock().unwrap() = key;
    let path = format!("/assets/{id}?download");
    let (status, length, total, largest) = streamed(s, admin, &path).await;
    assert_eq!((status, length, total), (200, HUGE.to_string(), HUGE));
    assert!(
        largest as u64 <= CHUNK,
        "no piece of the answer is larger than a chunk: {largest}"
    );
    let seek = 150 * 1024 * 1024 + 3;
    let range = format!("bytes={seek}-{}", seek + 9);
    let (code, said, got) = part(s, admin, &path, &[("range", &range)]).await;
    assert_eq!(
        (code, said),
        (206, format!("bytes {seek}-{}/{HUGE}", seek + 9))
    );
    assert_eq!(got, (seek..seek + 10).map(byte).collect::<Vec<u8>>());
    assert_eq!(
        store.wholes.load(Ordering::SeqCst),
        0,
        "the file is never read whole"
    );
    assert!(
        store.largest.load(Ordering::SeqCst) <= CHUNK.max(1024 * 1024),
        "reads are bounded"
    );
}

/// A JPEG of 3 by 2 pixels whose colour profile (24 full APP2 segments, about 1.5 MiB) comes before the segment that says its size. An upload keeps
/// a profile, as it does not keep camera data (issue #1515).
fn jpeg_with_large_metadata() -> Vec<u8> {
    let mut b = vec![0xFF, 0xD8];
    for _ in 0..24 {
        b.extend([0xFF, 0xE2, 0xFF, 0xFF]);
        b.extend(b"ICC_PROFILE\0");
        b.extend(std::iter::repeat_n(0x20, 0xFFFD - 12));
    }
    b.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x02, 0x00, 0x03, 0x03]);
    b.extend([1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 0xFF, 0xD9]);
    b
}

/// The type is told from the bytes even when the size of a JPEG comes after more than the first bytes read: shown in the page as a JPEG.
async fn a_jpeg_with_large_metadata(s: &Services, admin: &str) {
    let sent = jpeg_with_large_metadata();
    let id = upload(s, admin, "photo.jpg", &sent).await.json()["data"]["id"].as_i64();
    let got = get_asset(s, Some(admin), &format!("/assets/{}", id.unwrap()), &[]).await;
    assert_eq!((got.status, got.bytes.len()), (200, sent.len()));
    assert_eq!(got.header("content-type"), "image/jpeg");
    assert!(got.header("content-disposition").starts_with("inline;"));
}

/// Issue #964: an MP4 is sent as a video the browser plays in the page (its type, `inline`), and in parts, so it can seek.
async fn a_video(s: &Services, admin: &str) {
    let head = [&[0, 0, 0, 0x18][..], b"ftypmp42\0\0\0\0isommp42"].concat();
    let sent = [head, vec![7; 4096]].concat();
    let id = upload(s, admin, "clip.mp4", &sent).await.json()["data"]["id"].as_i64();
    let path = format!("/assets/{}", id.expect("an MP4 may be uploaded"));
    let got = get_asset(s, Some(admin), &path, &[("range", "bytes=100-199")]).await;
    assert_eq!(got.header("content-type"), "video/mp4");
    assert!(got.header("content-disposition").starts_with("inline;"));
    let n = sent.len();
    assert_eq!(
        (got.status, got.header("content-range"), got.bytes),
        (206, format!("bytes 100-199/{n}"), sent[100..200].to_vec())
    );
}

/// A JPEG with no frame (`FF D8 FF`, then 200 MiB of zeros): each request for a part, at the start or far into it, reads at most [`SNIFF_MOST`] bytes to
/// tell what it is, though the upload limit is 2 GiB, and sends it as bytes of no known type.
async fn a_broken_jpeg(s: &Services, store: &Pretending, admin: &str, id: i64, key: String) {
    *store.broken.lock().unwrap() = key;
    let path = format!("/assets/{id}");
    let seek = format!("bytes={}-{}", HUGE - 10, HUGE - 1);
    for range in ["bytes=0-9", seek.as_str()] {
        store.read.store(0, Ordering::SeqCst);
        let got = get_asset(s, Some(admin), &path, &[("range", range)]).await;
        assert_eq!(got.status, 206);
        assert_eq!(got.header("content-type"), "application/octet-stream");
        let read = store.read.load(Ordering::SeqCst);
        assert!(read <= SNIFF_MOST + 10, "{range}: {read} bytes read");
    }
}

#[tokio::test]
async fn a_part_of_a_file_is_sent_and_a_large_file_is_never_held_whole() {
    with_env(true, |env| async move {
        let store = Arc::new(Pretending::default());
        // An upload limit far above what may be read to tell a file's type: the read must not follow it.
        let limits = Limits {
            max_bytes: 2 * 1024 * 1024 * 1024,
            ..Limits::default()
        };
        let s: Services = Arc::new(env.offline_services().with_files(store.clone(), limits));
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let up = |name: &'static str| {
            let (s, admin) = (s.clone(), admin.clone());
            async move {
                upload(&s, &admin, name, &picture()).await.json()["data"]["id"]
                    .as_i64()
                    .unwrap()
            }
        };
        let picture = up("ranges.png").await;
        ranges_of_a_picture(&s, &admin, picture).await;
        if_range(&s, &admin, picture).await;
        range_of_a_copy(&s, &admin, picture).await;
        a_jpeg_with_large_metadata(&s, &admin).await;
        a_video(&s, &admin).await;
        let before = held(&store.inner).await;
        let id = up("huge.png").await;
        let key = held(&store.inner)
            .await
            .into_iter()
            .find(|k| !before.contains(k))
            .unwrap();
        a_file_of_200_mib(&s, &store, &admin, id, key).await;
        let before = held(&store.inner).await;
        let id = up("broken.png").await;
        let key = held(&store.inner)
            .await
            .into_iter()
            .find(|k| !before.contains(k));
        a_broken_jpeg(&s, &store, &admin, id, key.unwrap()).await;
    })
    .await;
}
