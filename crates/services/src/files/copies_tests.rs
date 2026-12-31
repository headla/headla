//! Tests of the count of the copies of a picture (issue #1493). A file of its own: the closest test,
//! `a_picture_keeps_its_first_copies_and_sends_the_others_without_keeping_them` (serve_copies_tests.rs), cannot move the time.

use super::*;
use crate::files::local::LocalDisk;
use crate::files::storage::{Kept, Memory};
use async_trait::async_trait;
use futures::FutureExt;
use headla_core::ApiResult;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::Semaphore;

async fn put(store: &Memory, keys: &[&str]) {
    for key in keys {
        store.put(key, vec![1]).await.unwrap();
    }
}

#[tokio::test]
async fn a_count_is_remembered_for_its_life_after_the_last_copy_and_then_made_again() {
    let (store, copies, start) = (Memory::default(), Copies::new(3), Instant::now());
    // The picture, one copy of it, and another picture whose key starts the same.
    put(&store, &["k", "k.a", "kk", "kk.a", "kk.b", "kk.c"]).await;
    assert!(copies.room(&store, "k", || start).await, "the second");
    // What another server keeps meanwhile is not seen yet.
    put(&store, &["k.b", "k.c", "k.d"]).await;
    let last = start + Duration::from_secs(1);
    assert!(copies.room(&store, "k", || last).await, "the third");
    assert!(!copies.room(&store, "k", || last).await, "never a fourth");
    assert!(!copies.room(&store, "kk", || last).await, "three are kept");
    store.forget("k").await.unwrap();
    assert!(copies.full(&store, "k", || last).await, "no place is left");
    let ends = last + LIFE;
    let before = ends - Duration::from_nanos(1);
    assert!(
        !copies.room(&store, "k", || before).await,
        "still remembered"
    );
    assert!(!copies.full(&store, "k", || ends).await, "counted again");
    for _ in 0..3 {
        assert!(copies.room(&store, "k", || ends).await, "asking took none");
    }
    let known = copies.known.lock().unwrap();
    let keys: Vec<&String> = known.keys().collect();
    assert_eq!(keys, ["k"], "the other picture is forgotten");
}

#[tokio::test]
async fn a_store_that_cannot_count_gets_no_copy() {
    // The folder of this store is a file: the test program.
    let broken = LocalDisk::new(std::env::current_exe().unwrap());
    let copies = Copies::default();
    assert!(!copies.room(&broken, "k", Instant::now).await);
    assert!(copies.full(&broken, "k", Instant::now).await);
}

/// A store with no copies whose listing takes `takes` on the clock of the test; that of the picture `slow` stands still until `go` lets it through.
struct Listing {
    lists: AtomicU64,
    clock: std::sync::Mutex<Instant>,
    takes: Duration,
    go: Semaphore,
}

impl Listing {
    fn taking(takes: Duration) -> Listing {
        Listing {
            lists: AtomicU64::new(0),
            clock: std::sync::Mutex::new(Instant::now()),
            takes,
            go: Semaphore::new(0),
        }
    }

    fn now(&self) -> Instant {
        *self.clock.lock().unwrap()
    }

    fn pass(&self, time: Duration) {
        *self.clock.lock().unwrap() += time;
    }
}

#[async_trait]
impl Storage for Listing {
    async fn copies(&self, key: &str) -> ApiResult<usize> {
        self.lists.fetch_add(1, Ordering::SeqCst);
        if key == "slow" {
            self.go.acquire().await.unwrap().forget();
        }
        self.pass(self.takes);
        Ok(0)
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        unreachable!("a count asks for the copies only")
    }
    async fn put(&self, _: &str, _: Vec<u8>) -> ApiResult<()> {
        unreachable!()
    }
    async fn get(&self, _: &str, _: u64) -> ApiResult<Option<Vec<u8>>> {
        unreachable!()
    }
    async fn size(&self, _: &str) -> ApiResult<Option<u64>> {
        unreachable!()
    }
    async fn read_range(&self, _: &str, _: u64, _: u64) -> ApiResult<Option<Vec<u8>>> {
        unreachable!()
    }
    async fn forget(&self, _: &str) -> ApiResult<()> {
        unreachable!()
    }
}

/// Extends no test: the closest, `a_count_is_remembered_for_its_life_after_the_last_copy_and_then_made_again`, has a store that lists at once.
#[tokio::test]
async fn the_life_of_a_count_starts_after_a_slow_listing() {
    let store = Listing::taking(Duration::from_secs(100));
    let (copies, now) = (Copies::new(1), || store.now());
    assert!(copies.room(&store, "k", now).await, "the only place");
    // The copy is still being written: the store does not show it yet.
    store.pass(LIFE - Duration::from_nanos(1));
    assert!(!copies.room(&store, "k", now).await, "still remembered");
    store.pass(Duration::from_nanos(1));
    assert!(copies.room(&store, "k", now).await, "counted again");
}

/// Extends no test: the closest, `two_sizes_asked_for_at_once_never_take_the_same_last_place` (serve_copies_tests.rs), asks for one picture.
#[tokio::test]
async fn a_slow_listing_holds_up_no_other_picture_and_is_made_once() {
    let store = Listing::taking(Duration::ZERO);
    let (copies, now) = (Copies::new(1), || store.now());
    let ask = |key| copies.room(&store, key, now);
    let mut both = pin!(futures::future::join(ask("slow"), ask("slow")));
    assert!(both.as_mut().now_or_never().is_none(), "it stands still");
    assert_eq!(ask("other").now_or_never(), Some(true), "counted meanwhile");
    assert_eq!(ask("other").now_or_never(), Some(false), "and remembered");
    store.go.add_permits(2);
    let both = tokio::time::timeout(Duration::from_secs(10), both).await;
    assert_eq!(both, Ok((true, false)), "one place, taken once");
    assert_eq!(store.lists.load(Ordering::SeqCst), 2, "once a picture");
}
