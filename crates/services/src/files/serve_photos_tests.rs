//! Tests of the memory a resize of a large photo takes (issue #1072): one photo at a time, also when a request is given up, one resize for one copy, and
//! a large copy read back in parts. A file of its own: the closest tests, in `serve_tests.rs`, whose store these use, have no room under 300 lines.

use super::*;
use headla_testkit::pictures::plain_jpeg;
use std::time::Duration;

/// A request for a copy of the picture of `s` that is given up while the picture is resized.
async fn given_up(s: &Services, store: &Counted) {
    let caller = Caller::system(None);
    let started = async {
        while store.whole_reads.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::select! {
        biased;
        _ = s.files.serve(1, width_2(), false, &caller, |_| false) => panic!("resized at once"),
        () = started => {}
    }
}

/// The closest test, `two_small_pictures_are_resized_at_once_and_a_large_one_alone` (turns_tests.rs), drops a turn by hand; here the request that
/// holds it goes away while the pixels are still in memory.
#[tokio::test]
async fn a_request_that_is_given_up_keeps_its_turn_until_its_work_ends() {
    let (s, store) = with_file(Counted::default(), plain_jpeg(8064, 6048)).await;
    given_up(&s, &store).await;
    assert!(!s.files.resizing.idle(), "and still counts");
    let ended = async {
        while !s.files.resizing.idle() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let ended = tokio::time::timeout(Duration::from_secs(60), ended).await;
    assert!(ended.is_ok(), "the turn ends with the work");
}

/// The closest test, `a_request_that_is_given_up_keeps_its_turn_until_its_work_ends`, has a photo that takes every turn, so nothing could run beside
/// it; a small picture leaves a turn free, and a repeated request must not use it for the same copy (issue #1191).
#[tokio::test]
async fn a_repeated_request_waits_for_the_work_of_the_one_that_was_given_up() {
    let (s, store) = with_file(Counted::default(), plain_jpeg(4000, 3000)).await;
    given_up(&s, &store).await;
    assert!(!s.files.resizing.idle(), "the first is still resized");
    let caller = Caller::system(None);
    let two_at_once = async {
        while !s.files.resizing.full() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let again = s.files.serve(1, width_2(), false, &caller, |_| false);
    let again = tokio::select! {
        biased;
        again = tokio::time::timeout(Duration::from_secs(60), again) => again,
        () = two_at_once => panic!("the same copy is resized twice at once"),
    };
    let again = again.expect("the lock ends with the work").unwrap();
    assert_eq!(again.transform, Some("applied"));
    assert_eq!(store.copies.load(Ordering::SeqCst), 1);
}

/// The closest test, `webp_of_a_jpeg` (files_formats.rs of the server), asks for the copy again after it was made, not while it is made. Two small
/// pictures are resized at the same time, a photo of 48 megapixels alone: a copy of either is made once (issue #1191).
#[tokio::test]
async fn two_requests_at_once_for_one_copy_resize_a_picture_of_any_size_once() {
    for picture in [png(4, 2), plain_jpeg(8064, 6048)] {
        let (s, store) = with_file(Counted::default(), picture).await;
        let caller = Caller::system(None);
        // The first request also builds the permissions: without it the second one would come too late to meet it.
        s.files
            .serve(1, None, false, &caller, |_| false)
            .await
            .unwrap();
        let ask = || s.files.serve(1, width_2(), false, &caller, |_| false);
        let (first, second) = tokio::join!(ask(), ask());
        let (first, second) = (first.unwrap(), second.unwrap());
        assert_eq!(
            (first.transform, &first.etag),
            (Some("applied"), &second.etag)
        );
        assert_eq!(first.content.size(), second.content.size());
        assert_eq!(store.whole_reads.load(Ordering::SeqCst), 1);
        assert_eq!(store.copies.load(Ordering::SeqCst), 1);
    }
}

/// The closest tests, in `serve_formats_tests.rs`, have copies of less than a chunk. The store fails when it is asked about the copy after it kept
/// it: the answer does not need that (issue #1191).
#[tokio::test]
async fn a_copy_larger_than_a_chunk_is_read_back_from_the_store_and_not_held() {
    // A PNG of 1230 by 71 pixels has 262,144 bytes as Headla writes it: one chunk.
    for (height, held) in [("71", true), ("72", false)] {
        let part = format!("0,0,1230,{height}");
        let t = asked(&[("crop", &part)]);
        let store = Counted {
            size_fails: true,
            ..Counted::default()
        };
        let (out, store) = serve(store, png(1230, 80), t).await;
        let content = out.unwrap().content;
        assert_eq!(content.size() == 262_144, held);
        assert_eq!(matches!(content, Content::Held(_)), held, "{height} rows");
        let key = format!("key1.w--h--cover-c0.0.1230.{height}.png");
        let copy = store.held.get(&key, u64::MAX).await.unwrap().unwrap();
        assert_eq!(copy.len() as u64, content.size(), "it is kept");
    }
}
