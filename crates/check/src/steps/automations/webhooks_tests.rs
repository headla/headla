//! Tests of the webhook step's waits (issue #998): the list of deliveries is read until every entry shows its final state, and
//! a delete the webhook for deleted never hears is reported with the wait limit and what the receiver did hear.

use super::*;
use headla_testkit::receiver::post;
use std::collections::VecDeque;

fn attempt(n: u64, status: &str, http: u64) -> Attempt {
    (n, status.to_string(), http)
}

/// A reader of the list that gives `reads` one after the other, then the last one again.
fn reads(reads: Vec<Vec<Attempt>>) -> impl FnMut() -> std::future::Ready<Vec<Attempt>> {
    let mut left: VecDeque<Vec<Attempt>> = reads.into();
    move || {
        let next = if left.len() > 1 { left.pop_front() } else { left.front().cloned() };
        std::future::ready(next.unwrap_or_default())
    }
}

// The closest existing test is `the_wait_ends_when_the_condition_holds_and_returns_what_was_found` in `wait.rs`: it covers
// the polling loop itself, not when the list of deliveries counts as final, so it cannot be extended.
#[tokio::test]
async fn the_list_is_read_until_the_second_delivery_shows_its_outcome_not_only_until_it_has_two_entries() {
    let want = [attempt(1, "retry", 500), attempt(2, "ok", 200)];
    let unsettled = vec![attempt(1, "retry", 500), attempt(2, "running", 0)];
    let mut seen = 0;
    let mut read = reads(vec![vec![attempt(1, "retry", 500)], unsettled, want.to_vec()]);
    let waited = listed(&want, Duration::from_secs(5), || {
        seen += 1;
        read()
    })
    .await;
    assert_eq!(waited, Ok(()));
    assert_eq!(seen, 3, "the read with two entries but no outcome yet does not end the wait");
}

#[tokio::test]
async fn a_list_that_never_settles_is_reported_with_the_limit_and_the_last_read() {
    let want = [attempt(1, "retry", 500), attempt(2, "ok", 200)];
    let unsettled = vec![attempt(1, "retry", 500), attempt(2, "running", 0)];
    let waited = listed(&want, Duration::from_millis(200), reads(vec![unsettled])).await;
    assert_eq!(
        waited.err(),
        Some(
            "timed out after 1 s waiting for the deliveries in the list: they are [(1, \"retry\", 500), (2, \"running\", 0)], \
             not [(1, \"retry\", 500), (2, \"ok\", 200)]"
                .into()
        )
    );
}

// The closest existing test is `no_test_delivery_within_the_limit_says_what_it_waited_for` in `page.rs`: it covers the wait
// for the test delivery of the webhook page, not the delete this step waits for, so it cannot be extended.
#[tokio::test]
async fn a_delete_the_webhook_never_hears_is_reported_with_the_limit_and_what_came() {
    let quiet = Receiver::start(&[], 200).await;
    post(&quiet.url, "item.created", r#"{"event":"item.created","item":7}"#).await;
    let heard = heard_delete(&quiet, 7, Duration::from_millis(200)).await;
    assert_eq!(
        heard.err(),
        Some(
            "timed out after 1 s waiting for the webhook for deleted to hear the delete of item 7; it heard item.created 7"
                .into()
        )
    );
    post(&quiet.url, "item.deleted", r#"{"event":"item.deleted","item":7}"#).await;
    assert_eq!(heard_delete(&quiet, 7, Duration::from_secs(5)).await, Ok(()));
}
