//! Tests of how many copies of a picture are kept (issue #1493). A file of its own: the closest tests, in `serve_tests.rs` and
//! `serve_photos_tests.rs`, whose store and helpers these use, make one copy of a picture each, and the first file has no room under 300 lines.

use super::*;
use crate::files::copies::Copies;
use crate::files::s3::{S3Settings, S3};
use crate::files::unkept::Unkept;
use futures::{future::join_all, StreamExt};
use headla_testkit::s3_server::{FakeS3, ACCESS_KEY, BUCKET, REGION, SECRET_KEY};

/// The keys the store holds, sorted.
async fn keys(store: &dyn Storage) -> Vec<String> {
    let kept = store.keys().await.unwrap();
    let mut keys: Vec<String> = kept.into_iter().map(|k| k.key).collect();
    keys.sort();
    keys
}

/// The answer for file 1, a picture, at this width.
async fn at_width(s: &Services, width: u32) -> Served {
    let t = asked(&[("width", &width.to_string())]);
    let system = Caller::system(None);
    let out = s.files.serve(1, t, false, &system, |_| false).await;
    let out = out.unwrap();
    assert_eq!(out.transform, Some("applied"), "{width}");
    out
}

async fn bytes(out: Served) -> Vec<u8> {
    let size = out.content.size();
    let chunks: Vec<_> = out.content.read(0, size).collect().await;
    chunks.into_iter().flat_map(Result::unwrap).collect()
}

/// With a limit of two, in `store`.
async fn keeps_two(store: Arc<dyn Storage>) {
    let mut s = with_store(store.clone(), png(4, 2)).await;
    s.files.copies = Copies::new(2);
    let (first, second) = (at_width(&s, 2).await, at_width(&s, 3).await);
    let kept = ["key1", "key1.w2-h--cover-c-.png", "key1.w3-h--cover-c-.png"];
    assert_eq!(keys(store.as_ref()).await, kept);
    let third = at_width(&s, 1).await;
    let etag = third.etag.clone();
    let third = bytes(third).await;
    assert_eq!(decode(&third).map(|p| (p.width, p.height)), Ok((1, 1)));
    assert_eq!(keys(store.as_ref()).await, kept, "the third is not kept");
    let again = at_width(&s, 1).await;
    assert_eq!(again.etag, etag);
    assert_eq!(bytes(again).await, third, "made again, the same");
    for (width, made) in [(2, first), (3, second)] {
        let read = at_width(&s, width).await;
        assert!(matches!(read.content, Content::Kept { .. }), "{width}");
        assert_eq!(read.etag, made.etag);
        assert_eq!(bytes(read).await, bytes(made).await);
    }
    s.files.delete(1, &Caller::system(None)).await.unwrap();
    assert!(keys(store.as_ref()).await.is_empty(), "every copy goes");
}

#[tokio::test]
async fn a_picture_keeps_its_first_copies_and_sends_the_others_without_keeping_them() {
    keeps_two(Arc::new(Memory::default())).await;
    let fake = FakeS3::start().await.unwrap();
    let settings = S3Settings {
        endpoint: fake.base().into(),
        bucket: BUCKET.into(),
        prefix: "headla/".into(),
        region: REGION.into(),
        access_key: ACCESS_KEY.into(),
        secret_key: SECRET_KEY.into(),
        max_bytes: 1,
    };
    keeps_two(Arc::new(S3::new(&settings).unwrap())).await;
    assert_eq!(fake.refused(), 0);
}

/// Extends no test: the closest, `two_requests_at_once_for_one_copy_resize_a_picture_of_any_size_once` (serve_photos_tests.rs), asks for one copy.
#[tokio::test]
async fn two_sizes_asked_for_at_once_never_take_the_same_last_place() {
    let (mut s, store) = with_file(Counted::default(), png(4, 2)).await;
    s.files.copies = Copies::new(1);
    tokio::join!(at_width(&s, 2), at_width(&s, 3));
    assert_eq!(store.whole_reads.load(Ordering::SeqCst), 2);
    assert_eq!(store.copies.load(Ordering::SeqCst), 1);
}

/// Extends no test: the closest, `a_picture_keeps_its_first_copies_and_sends_the_others_without_keeping_them`, sets a limit of its own.
#[tokio::test]
async fn a_picture_keeps_fifty_copies() {
    let (s, store) = with_file(Counted::default(), png(60, 1)).await;
    for width in 1..=52 {
        at_width(&s, width).await;
    }
    assert_eq!(store.copies.load(Ordering::SeqCst), 50);
    assert_eq!(store.whole_reads.load(Ordering::SeqCst), 52);
    // Issue #1579: a request that has the bytes of the last one is told so, and the copy is not made for it.
    let (t, system) = (asked(&[("width", "52")]), Caller::system(None));
    let mut tag = String::new();
    for (has, reads) in [(false, 53), (true, 53)] {
        let same = |asked: &str| has && asked == tag;
        let out = s.files.serve(1, t.clone(), false, &system, same).await;
        let out = out.unwrap();
        assert_eq!(matches!(out.content, Content::Unmade), has);
        assert_eq!(out.transform, Some("applied"));
        assert_eq!(store.whole_reads.load(Ordering::SeqCst), reads);
        tag = out.etag;
    }
}

/// The answer for file 1, a picture 1230 wide, cut to its first `rows`.
async fn rows(s: &Services, rows: &str) -> ApiResult<Served> {
    rows_for(s, rows, &Caller::system(None)).await
}

async fn rows_for(s: &Services, rows: &str, caller: &Caller) -> ApiResult<Served> {
    let t = asked(&[("crop", &format!("0,0,1230,{rows}"))]);
    s.files.serve(1, t, false, caller, |_| false).await
}

/// Extends no test: the closest, `a_copy_larger_than_a_chunk_is_read_back_from_the_store_and_not_held` (serve_photos_tests.rs), keeps its copy, so
/// nothing of it stays in memory.
#[tokio::test]
async fn copies_that_are_not_kept_hold_a_fixed_amount_of_memory_while_they_are_sent() {
    let (mut s, store) = with_file(Counted::default(), png(1230, 80)).await;
    s.files.copies = Copies::new(0);
    // A copy of 71 rows is one chunk; one of 72 is more.
    let sent = rows(&s, "72").await.unwrap().content;
    let size = sent.size();
    assert_eq!(format!("{sent:?}"), format!("Once({size} bytes)"));
    let mut whole = sent.clone().read(0, size);
    let mut read = whole.next().await.unwrap().unwrap();
    assert_eq!(read.len() as u64, 262_144, "a chunk at a time");
    read.extend(whole.next().await.unwrap().unwrap());
    assert!(whole.next().await.is_none());
    assert_eq!(decode(&read).map(|p| p.height), Ok(72));
    drop((sent, whole));

    // Room for one byte less than two of them.
    s.files.unkept = Unkept::new(2 * size - 1);
    let mut slow = rows(&s, "72").await.unwrap().content.read(0, size);
    assert!(slow.next().await.is_some(), "it has begun");
    let refused = rows(&s, "72").await;
    assert!(
        matches!(refused, Err(ApiError::Unavailable(_))),
        "{refused:?}"
    );
    assert!(rows(&s, "71").await.is_ok(), "a chunk needs no room");
    drop(slow);
    let sent = rows(&s, "72").await;
    assert!(sent.is_ok(), "the room is free again");
    drop(sent);
    s.files.unkept = Unkept::new(10);
    let alone = rows(&s, "72").await;
    assert!(alone.is_ok(), "one larger than the room is sent alone");
    // The room of a server: 256 MiB, which two answers of a half fill.
    let room = Unkept::default();
    let half = |who| room.content(vec![0; 128 * MIB as usize], who);
    let both = (half("a"), half("b"));
    assert!(both.0.is_ok() && both.1.is_ok());
    let more = room.content(vec![0; 262_145], "c");
    assert!(more.is_err(), "not a byte more");
    assert_eq!(store.copies.load(Ordering::SeqCst), 0);
}

/// A picture that keeps no copies, with room for four of 72 rows: one for each caller.
async fn room_for_four() -> (Services, Arc<Counted>) {
    let (mut s, store) = with_file(Counted::default(), png(1230, 80)).await;
    s.files.copies = Copies::new(0);
    let size = rows(&s, "72").await.unwrap().content.size();
    s.files.unkept = Unkept::new(4 * size);
    store.whole_reads.store(0, Ordering::SeqCst);
    (s, store)
}

/// Issue #1579. Extends no test: the closest, `copies_that_are_not_kept_hold_a_fixed_amount_of_memory_while_they_are_sent`, has one caller.
#[tokio::test]
async fn a_slow_reader_leaves_room_for_others_and_a_refused_copy_is_not_made() {
    let (mut s, store) = room_for_four().await;
    let at = |ip: &str, user: Option<&str>, token: Option<&str>| Caller {
        ip: Some(ip.into()),
        token: token.map(String::from),
        ..Caller::system(user.map(String::from))
    };
    let (home, beside) = ("2001:db8:1:2::1", "2001:db8:1:2::2");
    let visitor = at(home, None, None);
    let mut slow = vec![rows_for(&s, "72", &visitor).await.unwrap()];
    for same in [&visitor, &at(beside, None, None)] {
        let refused = rows_for(&s, "72", same).await;
        assert!(matches!(refused, Err(ApiError::Unavailable(_))));
    }
    let small = rows_for(&s, "71", &visitor).await;
    assert!(small.is_ok(), "a chunk needs no room");
    // People and API tokens have a share of their own, wherever they are.
    let others = [
        at(home, Some("u1"), None),
        at(home, None, Some("t1")),
        at(home, None, Some("t2")),
    ];
    for other in &others {
        slow.push(rows_for(&s, "72", other).await.unwrap());
        assert!(rows_for(&s, "72", other).await.is_err());
    }
    let last = at(home, Some("u2"), None);
    assert!(rows_for(&s, "72", &last).await.is_err(), "all is taken");
    let reads = || store.whole_reads.load(Ordering::SeqCst);
    assert_eq!(reads(), 5, "nothing was made for the refused ones");
    s.files.copies = Copies::new(1);
    let kept = rows_for(&s, "72", &last).await.unwrap().content;
    assert!(
        matches!(kept, Content::Kept { .. }),
        "a kept copy needs none"
    );
    slow.remove(0);
    s.files.copies = Copies::new(0);
    let again = rows_for(&s, "73", &last).await;
    assert!(again.is_err(), "one row more than there is room for");
    let free = rows_for(&s, "72", &visitor).await;
    assert!(free.is_ok(), "the room is free again");
}

/// Issue #1579. Extends no test: the closest, `a_slow_reader_leaves_room_for_others_and_a_refused_copy_is_not_made`, asks one after the other, so each
/// request sees what the ones before it hold.
#[tokio::test]
async fn copies_asked_for_at_once_that_find_no_room_are_not_made_when_their_turn_comes() {
    let (s, store) = room_for_four().await;
    let turn = s.files.resizing.take(None).await.unwrap();
    let asks = ["72", "73", "74", "75", "76", "77"].map(|n| rows(&s, n));
    // All of them wait for a turn while nothing is held.
    let (answers, ()) = tokio::join!(join_all(asks), async { drop(turn) });
    let refused = |a: &&ApiResult<Served>| matches!(a, Err(ApiError::Unavailable(_)));
    assert_eq!(answers.iter().filter(refused).count(), 5);
    assert_eq!(answers.iter().filter(|a| a.is_ok()).count(), 1);
    let made = store.whole_reads.load(Ordering::SeqCst);
    assert!(made <= 2, "only the two of the first turns: {made}");
}

/// Issue #1579. Extends no test: the closest, `a_slow_reader_leaves_room_for_others_and_a_refused_copy_is_not_made`, has PNG copies only, whose size
/// does not depend on a quality.
#[tokio::test]
async fn what_is_refused_before_it_is_made_follows_the_format_and_the_quality() {
    let (mut s, store) = with_file(Counted::default(), png(1230, 1000)).await;
    s.files.copies = Copies::new(0);
    let caller = Caller::system(None);
    let ask = |q: &[(&str, &str)]| s.files.serve(1, asked(q), false, &caller, |_| false);
    let warm = ask(&[("width", "2")]).await;
    assert!(warm.is_ok());
    let taken = s.files.unkept.content(vec![0; 256 * MIB as usize], "x");
    assert!(taken.is_ok(), "all the room is taken");
    store.whole_reads.store(0, Ordering::SeqCst);
    let reads = || store.whole_reads.load(Ordering::SeqCst);
    let (jpeg, part) = (("format", "jpeg"), ("crop", "0,0,1230,200"));
    for large in [&[jpeg][..], &[("format", "webp"), part]] {
        let out = ask(large).await;
        assert!(matches!(out, Err(ApiError::Unavailable(_))), "{large:?}");
        assert_eq!(reads(), 0, "{large:?} is not made");
    }
    let small = ask(&[jpeg, ("quality", "10")]).await;
    assert!(small.is_ok(), "less than a chunk needs no room");
    assert_eq!(reads(), 1);
    drop(taken);
    // A crop far outside the picture is told so, whatever its size would be.
    let far = ask(&[("crop", "0,0,4294967295,4294967295")]).await;
    assert!(matches!(far, Err(ApiError::InvalidQuery(_))), "{far:?}");
}
