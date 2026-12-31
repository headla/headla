//! Tests of what goes out for a kept file (merge gate of #289): which bytes decide its type, how far they are read, what is resized and what
//! a browser may show inline. A new file: the closest test, `a_copy_has_its_own_etag_and_another_file_has_another` (files_tests.rs), checks
//! tags without a file; these serve kept bytes through `FileService::serve`, which needs an item and a store, and files_tests.rs has no room
//! for them under 300 lines.

use super::{png, uploads_allowed};
use crate::files::content::Content;
use crate::files::serve::RESIZE_MOST;
use crate::files::storage::{Kept, Memory, Storage};
use crate::files::Served;
use crate::testing::services;
use crate::Services;
use async_trait::async_trait;
use headla_core::files::{png::decode, Limits, Transform, COLLECTION};
use headla_core::*;
use headla_testkit::pictures::MOVING_WEBP;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[path = "serve_copies_tests.rs"]
mod copies;
#[path = "serve_formats_tests.rs"]
mod formats;
#[path = "serve_names_tests.rs"]
mod names;
#[path = "serve_photos_tests.rs"]
mod photos;

const MIB: u64 = 1024 * 1024;

/// A memory store that counts its part reads and may say the original (`key1`) is larger than the bytes it holds. A read loop that never ends is
/// refused after 64 reads, so such a fault fails a test at once instead of hanging the run.
#[derive(Default)]
struct Counted {
    held: Memory,
    said: Option<u64>,
    reads: AtomicU64,
    read_bytes: AtomicU64,
    /// Whole reads of the original (`key1`).
    whole_reads: AtomicU64,
    /// Does the store fail to say the size of a copy once it has kept one (issue #1191)?
    size_fails: bool,
    copies: AtomicU64,
}

#[async_trait]
impl Storage for Counted {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.copies.fetch_add(1, Ordering::SeqCst);
        self.held.put(key, bytes).await
    }
    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        if key == "key1" {
            // As a disk or a network does, it takes a moment, so another request comes in between.
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            self.whole_reads.fetch_add(1, Ordering::SeqCst);
        }
        self.held.get(key, most).await
    }
    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        if !crate::files::storage::valid_key(key) {
            return Err(ApiError::internal("the store was asked for no key"));
        }
        if self.size_fails && self.copies.load(Ordering::SeqCst) > 0 {
            return Err(ApiError::internal("the store does not answer"));
        }
        let said = self.said.filter(|_| key == "key1");
        Ok(said.or(self.held.size(key).await?))
    }
    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        if self.reads.fetch_add(1, Ordering::SeqCst) >= 64 {
            return Err(ApiError::internal("read again and again"));
        }
        let read = self.held.read_range(key, start, len).await?;
        let n = read.as_ref().map_or(0, |r| r.len() as u64);
        self.read_bytes.fetch_add(n, Ordering::SeqCst);
        Ok(read)
    }
    async fn forget(&self, key: &str) -> ApiResult<()> {
        self.held.forget(key).await
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        self.held.keys().await
    }
}

/// The services with `bytes` kept as file 1 in `store`.
async fn with_file(store: Counted, bytes: Vec<u8>) -> (Services, Arc<Counted>) {
    let store = Arc::new(store);
    let s = with_store(store.clone(), bytes).await;
    store.copies.store(0, Ordering::SeqCst);
    (s, store)
}

/// The services with `bytes` kept as file 1 in a store of any kind.
async fn with_store(store: Arc<dyn Storage>, bytes: Vec<u8>) -> Services {
    store.put("key1", bytes).await.unwrap();
    with_key(store, "key1")
}

/// The services with a file 1 whose item says its bytes are under `key`.
fn with_key(store: Arc<dyn Storage>, key: &str) -> Services {
    let (s, fakes) = services(uploads_allowed());
    let s = s.with_files(store, Limits::default());
    let row = json!({"id": 1, "filename": "a.bin", "storage": key});
    let values = row.as_object().cloned().unwrap_or_default();
    fakes
        .items
        .rows
        .lock()
        .unwrap()
        .push((COLLECTION.into(), Key::from(1_i64), values));
    s
}

/// `bytes` kept as file 1 in `store`, served with `t` (shown, not downloaded) to a superuser.
async fn serve(
    store: Counted,
    bytes: Vec<u8>,
    t: Option<Transform>,
) -> (ApiResult<Served>, Arc<Counted>) {
    let (s, store) = with_file(store, bytes).await;
    let served = s
        .files
        .serve(1, t, false, &Caller::system(None), |_| false)
        .await;
    (served, store)
}

/// A JPEG 200 wide and 300 high whose frame comes after `metadata`.
fn jpeg(metadata: &[u8]) -> Vec<u8> {
    let frame = [0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x00, 0xC8, 0x03];
    [&[0xFF, 0xD8][..], metadata, &frame].concat()
}

fn asked(q: &[(&str, &str)]) -> Option<Transform> {
    let pairs = q.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    Transform::parse(&pairs.collect::<Vec<_>>()).unwrap()
}

fn width_2() -> Option<Transform> {
    asked(&[("width", "2")])
}

#[tokio::test]
async fn a_png_jpeg_or_webp_is_resized_and_only_a_picture_is_shown_inline_or_told_it_was_not_resized(
) {
    let (png_out, _) = serve(Counted::default(), png(4, 2), width_2()).await;
    let png_out = png_out.unwrap();
    assert_eq!(
        (
            png_out.content_type.as_str(),
            png_out.inline,
            png_out.transform
        ),
        ("image/png", true, Some("applied"))
    );
    let Content::Held(resized) = png_out.content else {
        panic!("a resized copy is held")
    };
    assert_eq!(decode(&resized).map(|p| p.width), Ok(2));
    let gif = [b"GIF89a".as_slice(), &[1, 0, 1, 0, 0, 0, 0, 0x3B]].concat();
    let (gif, _) = serve(Counted::default(), gif, width_2()).await;
    let gif = gif.unwrap();
    assert_eq!(
        (gif.content_type.as_str(), gif.inline, gif.transform),
        ("image/gif", true, Some("unsupported")),
        "a GIF is sent as it is, shown in the page"
    );
    let (moving, store) = serve(Counted::default(), MOVING_WEBP.to_vec(), width_2()).await;
    let moving = moving.unwrap();
    assert_eq!(
        (moving.content_type.as_str(), moving.transform),
        ("image/webp", Some("unsupported")),
        "an animation is sent as it is and keeps moving"
    );
    assert_eq!(store.whole_reads.load(Ordering::SeqCst), 0);
    let (broken, _) = serve(Counted::default(), jpeg(&[]), width_2()).await;
    assert!(
        matches!(broken, Err(ApiError::UnsupportedMediaType(_))),
        "a damaged JPEG cannot be resized: {broken:?}"
    );
    let (text, _) = serve(
        Counted::default(),
        b"<b>plain words</b>".to_vec(),
        width_2(),
    )
    .await;
    let text = text.unwrap();
    assert_eq!(
        (text.content_type.as_str(), text.inline, text.transform),
        ("text/plain", false, None),
        "text is never shown in the page, nor said to be a picture that was not resized"
    );
    // Issue #964: a video is played in the page, never resized nor said to be a picture.
    let mp4 = [&[0, 0, 0, 0x18][..], b"ftypmp42\0\0\0\0isommp42"].concat();
    let (video, _) = serve(Counted::default(), mp4, width_2()).await;
    let video = video.unwrap();
    assert_eq!(
        (video.content_type.as_str(), video.inline, video.transform),
        ("video/mp4", true, None)
    );
}

#[tokio::test]
async fn a_jpeg_with_over_a_megabyte_of_metadata_is_a_picture_and_a_png_is_read_at_its_start_only()
{
    // 24 segments of 65,537 bytes: the frame starts 1.5 MiB in, past the first part read and before the most that is read.
    let segment = [&[0xFF, 0xE1, 0xFF, 0xFF][..], &[0u8; 65_533]].concat();
    let (out, store) = serve(Counted::default(), jpeg(&segment.repeat(24)), None).await;
    let out = out.unwrap();
    assert_eq!(
        (out.content_type.as_str(), out.inline),
        ("image/jpeg", true)
    );
    assert_eq!(store.reads.load(Ordering::SeqCst), 2, "two parts of 1 MiB");
    let big_png = [png(4, 2), vec![0; 3 * MIB as usize]].concat();
    let (out, store) = serve(Counted::default(), big_png, None).await;
    assert_eq!(out.unwrap().content_type, "image/png");
    assert_eq!(
        store.read_bytes.load(Ordering::SeqCst),
        MIB,
        "a PNG says what it is in its first part: nothing more is read"
    );
    // Issue #964: stray bytes after a segment, to the end, are skipped but never make the read go on.
    let stray = [
        &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0][..],
        &[0x12; 3 * MIB as usize],
    ]
    .concat();
    let (out, store) = serve(Counted::default(), stray, None).await;
    assert_eq!(out.unwrap().content_type, "application/octet-stream");
    assert_eq!(
        store.read_bytes.load(Ordering::SeqCst),
        MIB,
        "a broken JPEG: its first part only"
    );
}

#[tokio::test]
async fn a_store_that_holds_fewer_bytes_than_it_says_is_read_to_its_end_and_no_further() {
    // The start of a JPEG cut inside a segment; the store says the file has 3 MiB.
    let cut = [&[0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF][..], &[0u8; 100]].concat();
    let store = Counted {
        said: Some(3 * MIB),
        ..Counted::default()
    };
    let (out, store) = serve(store, cut, None).await;
    let out = out.unwrap();
    assert_eq!(
        (out.content_type.as_str(), out.inline),
        ("application/octet-stream", false)
    );
    assert_eq!(
        store.reads.load(Ordering::SeqCst),
        2,
        "the bytes, then the end"
    );
}

#[tokio::test]
async fn a_picture_above_the_resize_cap_is_refused_without_a_whole_read_and_one_at_the_cap_is_resized(
) {
    // The store says the PNG is one byte above the cap (it could be padded with chunks to hundreds of MiB).
    let store = Counted {
        said: Some(RESIZE_MOST + 1),
        ..Counted::default()
    };
    let (out, store) = serve(store, png(4, 2), width_2()).await;
    assert!(
        matches!(out, Err(ApiError::InvalidQuery(_))),
        "a resize of a picture above the cap is refused: {out:?}"
    );
    assert_eq!(
        store.whole_reads.load(Ordering::SeqCst),
        0,
        "the original is never read whole"
    );
    let at_the_cap = || Counted {
        said: Some(RESIZE_MOST),
        ..Counted::default()
    };
    // The picture grew after the store said its size (issue #1839).
    let grown = [png(4, 2), vec![0; RESIZE_MOST as usize]].concat();
    let (out, _) = serve(at_the_cap(), grown, width_2()).await;
    assert!(out.is_err(), "larger than the cap when it is read: {out:?}");
    let (out, store) = serve(at_the_cap(), png(4, 2), width_2()).await;
    assert_eq!(out.unwrap().transform, Some("applied"));
    assert_eq!(store.whole_reads.load(Ordering::SeqCst), 1);
    assert_eq!(
        RESIZE_MOST,
        64 * MIB,
        "the cap does not follow the upload limit"
    );
}
