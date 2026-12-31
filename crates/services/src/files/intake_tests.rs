//! Tests of the memory of the uploads (issue #1489). A file of its own: the closest tests, in `turns_tests.rs` and `serve_copies_tests.rs`, hold
//! other budgets, which are taken in one piece; this one is taken as the bytes come in, and only for so long.

use super::*;
use crate::files::storage::{Kept, Memory, Storage};
use crate::files::Upload;
use crate::testing::logs::{capture_lines, names};
use crate::testing::services;
use async_trait::async_trait;
use futures::FutureExt;
use headla_core::{ApiError, Caller};
use std::sync::Arc;
use tokio::sync::Notify;

const KB: usize = 1024;
const MB: usize = 1024 * KB;
const LONG: Duration = Duration::from_secs(60);
const SHORT: Duration = Duration::from_millis(50);

/// Room for `most` bytes, all of it for whoever comes, in which an upload waits for `patience`.
fn small(most: usize, patience: Duration) -> Intake {
    Intake {
        room: Room::new((most, most), patience, FULL),
    }
}

/// The upload was told to come back in five seconds.
fn is_busy(refused: ApiResult<()>) {
    let e = refused.unwrap_err();
    assert_eq!((e.status(), e.retry_after()), (503, Some(5)), "{e}");
}

fn free(intake: &Intake) -> usize {
    intake.room.free()
}

#[test]
fn the_budget_is_four_of_the_largest_files_and_at_least_128_mib() {
    let of = |max_bytes| {
        let limits = Limits {
            max_bytes,
            ..Limits::default()
        };
        free(&Intake::new(&limits))
    };
    assert_eq!(free(&Intake::new(&Limits::default())), 128 * MB);
    assert_eq!((of(1), of(32 * MB as u64)), (128 * MB, 128 * MB));
    assert_eq!(of(100 * MB as u64), 400 * MB);
    assert_eq!(of(u64::MAX), Semaphore::MAX_PERMITS, "never a panic");
}

/// A new test: the closest, `an_upload_that_finds_no_room_waits_and_goes_on_when_another_ends`, is about the room of all uploads, which has to be
/// free here.
#[tokio::test]
async fn one_person_holds_a_half_of_the_room_and_the_others_still_upload() {
    let mut intake = Intake::new(&Limits::default());
    intake.room.patience = SHORT;
    let mut held = vec![];
    for _ in 0..128 {
        held.push(intake.begin("ada").await.unwrap());
    }
    assert_eq!(free(&intake), 64 * MB, "a half is left");
    // Neither another upload of the same person nor more bytes of one that runs.
    let mut bytes = Vec::new();
    let refused = [
        intake.begin("ada").await.map(|_| ()),
        held[0].add(&mut bytes, b"x", 100).await,
    ];
    refused.into_iter().for_each(is_busy);
    // Somebody else sends a file of the largest size meanwhile.
    let largest = Limits::default().max_bytes;
    let file = vec![1; usize::try_from(largest).unwrap()];
    let mut other = intake.begin("grace").await.unwrap();
    other.add(&mut bytes, &file, largest).await.unwrap();
    assert_eq!(free(&intake), 64 * MB - AHEAD - file.len());
    // What one upload gives back is there for the next one of its person.
    held.truncate(127);
    held.push(intake.begin("ada").await.unwrap());
    assert!(intake.begin("ada").await.is_err());
    drop((held, other));
    assert_eq!(free(&intake), 128 * MB);
    drop(intake.begin("grace").await.unwrap());
    assert_eq!(intake.room.holders.keys(), ["grace"], "ada is forgotten");
}

#[tokio::test]
async fn a_share_counts_all_the_memory_of_the_bytes_and_grows_in_steps_up_to_the_largest_file() {
    let intake = small(8 * MB, SHORT);
    let mut share = intake.begin("ada").await.unwrap();
    assert_eq!(free(&intake), 8 * MB - 512 * KB, "what is read ahead");
    let (mut bytes, most) = (Vec::new(), MB as u64);
    let mut sizes = vec![];
    for n in 0..16u8 {
        share.add(&mut bytes, &[n; 64 * KB], most).await.unwrap();
        assert_eq!(free(&intake), 8 * MB - AHEAD - bytes.capacity());
        sizes.push(bytes.capacity() / KB);
    }
    sizes.dedup();
    assert_eq!(sizes, [64, 128, 192, 288, 432, 648, 972, 1024]);
    let sent: Vec<u8> = (0..16u8).flat_map(|n| [n; 64 * KB]).collect();
    assert_eq!(bytes, sent);
    // A chunk larger than a step gets the room it needs.
    let mut other = Vec::new();
    share.add(&mut other, &[1; 100 * KB], most).await.unwrap();
    assert_eq!(other.capacity(), 100 * KB);
    // One that fits in the memory there is takes no more.
    let mut third = Vec::new();
    for size in [10, 64 * KB - 10] {
        share.add(&mut third, &vec![1; size], most).await.unwrap();
        assert_eq!(third.capacity(), 64 * KB);
    }
    drop(share);
    assert_eq!(free(&intake), 8 * MB, "all of it is given back");
}

#[test]
fn a_very_large_file_grows_by_one_gib_at_most() {
    let gib = 1024 * MB;
    assert_eq!(grown(4 * gib, 4 * gib + 1, usize::MAX), 5 * gib);
    assert_eq!(grown(gib, gib + 1, usize::MAX), gib + gib / 2);
}

#[tokio::test]
async fn an_upload_that_finds_no_room_waits_and_goes_on_when_another_ends() {
    let intake = small(2 * AHEAD, LONG);
    let (first, second) = (
        intake.begin("ada").await.unwrap(),
        intake.begin("ada").await,
    );
    let mut second = second.unwrap();
    assert!(
        intake.begin("ada").now_or_never().is_none(),
        "one more waits"
    );
    let mut bytes = Vec::new();
    let mut going = Box::pin(second.add(&mut bytes, b"abc", 10));
    assert!(
        going.as_mut().now_or_never().is_none(),
        "a share that grows"
    );
    drop(first);
    going.await.unwrap();
    assert_eq!(bytes, b"abc");
    assert_eq!(free(&intake), AHEAD - 10);
}

#[tokio::test]
async fn an_upload_that_waits_too_long_is_refused_and_takes_nothing() {
    let intake = small(AHEAD + 100, SHORT);
    let mut share = intake.begin("ada").await.unwrap();
    let mut bytes = Vec::new();
    let refused = [
        intake.begin("ada").await.map(|_| ()),
        share.add(&mut bytes, &[0; 101], 200).await,
    ];
    refused.into_iter().for_each(is_busy);
    assert_eq!((bytes.capacity(), free(&intake)), (0, 100));
    drop(share);
    assert_eq!(free(&intake), AHEAD + 100);
}

/// How a write of [`Slow`] ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum End {
    #[default]
    Kept,
    Refused,
    Panics,
}

/// A store that says when a write has begun, and ends it when it is told to.
#[derive(Default)]
struct Slow {
    how: End,
    begun: Notify,
    end: Notify,
    kept: Memory,
}

#[async_trait]
impl Storage for Slow {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.begun.notify_one();
        self.end.notified().await;
        match self.how {
            End::Kept => self.kept.put(key, bytes).await,
            End::Refused => Err(ApiError::internal("the disk is full")),
            End::Panics => panic!("the driver broke"),
        }
    }
    // The marker of the project comes before the first file (issue #1863), and it is not what is slow here.
    async fn put_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        self.kept.put_new(key, bytes).await
    }
    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        self.kept.get(key, most).await
    }
    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        self.kept.size(key).await
    }
    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        self.kept.read_range(key, start, len).await
    }
    async fn forget(&self, key: &str) -> ApiResult<()> {
        self.kept.forget(key).await
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        self.kept.keys().await
    }
}

/// A store goes on with a write when the client has gone, and holds the bytes meanwhile. A write that fails then leaves no item without bytes,
/// and the log tells of it, because no answer does (issue #1612).
#[tokio::test]
async fn the_share_is_held_until_the_store_has_the_bytes_also_when_the_client_goes_away() {
    for (how, kept, told) in [
        (End::Kept, 1, ""),
        (End::Refused, 0, "the disk is full"),
        (End::Panics, 0, "storing a file stopped"),
    ] {
        let (logged, _guard) = capture_lines();
        let store = Arc::new(Slow {
            how,
            ..Slow::default()
        });
        let (s, fakes) = services(crate::files::tests::uploads_allowed());
        let s = s.with_files(store.clone(), Limits::default());
        given_up(&s, &store).await;
        let mut keys = store.keys().await.unwrap();
        keys.retain(|k| k.key != crate::files::owner::MARKER);
        assert_eq!(keys.len(), kept, "{how:?}: bytes");
        assert_eq!(fakes.items.rows.lock().unwrap().len(), kept, "{how:?}");
        let lines = names(&logged);
        let failure = lines.iter().find(|l| l.contains("could not be stored"));
        assert_eq!(failure.is_some(), how != End::Kept, "{how:?}: {lines:?}");
        assert!(failure.is_none_or(|l| l.contains(told) && l.contains("file=")));
    }
}

/// Upload a file whose request is given up while the store writes, then let the write end and wait until its share is given back.
async fn given_up(s: &crate::Services, store: &Slow) {
    let ada = Caller::system(Some("ada".into()));
    let whole = free(&s.files.intake);
    let mut share = s.files.begin(&ada).await.unwrap();
    let mut bytes = Vec::new();
    share.add(&mut bytes, b"words", 100).await.unwrap();
    let up = Upload {
        filename: "a.txt".into(),
        bytes,
        share: Some(share),
        ..Upload::default()
    };
    let sent = tokio::select! {
        _ = s.files.upload(up, &ada) => false,
        _ = store.begun.notified() => true,
    };
    assert!(sent, "the request is given up while the store writes");
    assert_eq!(free(&s.files.intake), whole - AHEAD - 100);
    store.end.notify_one();
    let back = async {
        while free(&s.files.intake) < whole {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(LONG, back).await.unwrap();
}
