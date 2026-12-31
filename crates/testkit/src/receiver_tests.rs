//! Tests of the receiver's waits (issue #989): a wait ends on the request itself and gives back what came when its limit
//! passes. A wait for one kind of request among others is covered by `the_test_delivery_is_found_when_another_event_came_first`
//! in the self-test's webhook page step, which waits through `Receiver::within`.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// The closest existing test is `the_wait_returns_as_soon_as_enough_items_are_there` in `wait_tests.rs`: it waits on a
// closure, not on requests a receiver hears, and that file is at the size limit, so it cannot be extended.
//
// A poll loop would also end soon after the request, so the test counts the looks instead (issue #998): a wait that wakes
// on the request looks once at the start and once when the request comes, while a poll looks every few milliseconds of the
// 300 ms before it.
#[tokio::test]
async fn the_wait_ends_when_the_request_comes_not_after_a_fixed_number_of_polls() {
    let receiver = Receiver::start(&[], 200).await;
    let url = receiver.url.clone();
    let later = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        post(&url, "item.created", "{}").await;
    });
    let start = Instant::now();
    let looks = AtomicUsize::new(0);
    let got = receiver
        .within(Duration::from_secs(30), |s| {
            looks.fetch_add(1, Ordering::SeqCst);
            !s.is_empty()
        })
        .await;
    let _ = later.await;
    assert_eq!(got.len(), 1);
    assert_eq!(
        looks.load(Ordering::SeqCst),
        2,
        "one look at the start, one when the request came"
    );
    assert!(start.elapsed() >= Duration::from_millis(300));
}

// The closest existing test is `too_few_items_at_the_limit_fail_with_the_count` in `wait_tests.rs`: that wait panics
// on a closure, while this one gives back what the receiver heard so a self-test step can report it, so it cannot be
// extended.
#[tokio::test]
async fn at_the_limit_the_wait_gives_back_what_came() {
    let receiver = Receiver::start(&[], 200).await;
    post(&receiver.url, "item.created", "{}").await;
    let start = Instant::now();
    let got = receiver
        .within(Duration::from_millis(200), |s| s.len() >= 2)
        .await;
    assert_eq!(got.len(), 1);
    assert!(start.elapsed() >= Duration::from_millis(200));
}
