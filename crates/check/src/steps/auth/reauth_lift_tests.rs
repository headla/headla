//! Tests of the clean-up of the `reauth-field` step (issue #852). Closest test: none in this crate reads a limiter; the
//! limiter's own tests (`limiter_tests.rs` in headla-services) prove the lift, these prove what the step reports about it.

use super::*;
use headla::libs::cache::Cache;
use headla::libs::core::{PER_EMAIL, PER_IP};
use std::sync::Arc;

const SCOPE: &str = "reauth";

/// A limiter without Redis (its counters live in memory), with `per_minute` tries a minute for the flood guard.
fn limiter(per_minute: u32) -> Limiter {
    let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:check:lift:"));
    Limiter::with_flood_limit(cache, per_minute)
}

/// The person `id` locked from `ip`, as the step leaves them: the free wrong tries and one more.
async fn locked(l: &Limiter, ip: &str, id: &str) {
    for _ in 0..=PER_EMAIL.free {
        l.failed_in(SCOPE, ip, id).await;
    }
}

#[tokio::test]
async fn a_local_lift_frees_the_address_and_the_person() {
    let l = limiter(1000);
    locked(&l, "10.0.0.1", "u1").await;
    let lifted = lift(Some(&l), SCOPE, Some("10.0.0.1"), "u1").await;
    assert!(lifted.is_ok(), "{lifted:?}");
    assert!(l.check_in(SCOPE, "10.0.0.1", "u1").await.is_ok());
}

#[tokio::test]
async fn a_lock_the_lift_missed_fails_the_clean_up() {
    // The proof that runs after the lift, on locks the lift did not clear: the browser's address locked by the free wrong
    // tries of one person each, and then the person alone.
    let l = limiter(1000);
    for n in 0..=PER_IP.free {
        l.failed_in(SCOPE, "10.0.0.1", &format!("p{n}")).await;
    }
    let e = proved(&l, SCOPE, "10.0.0.1", "u1").await.err().unwrap_or_default();
    assert!(e.contains("still refuses") && e.contains("10.0.0.1"), "{e}");
    let l = limiter(1000);
    locked(&l, "10.0.0.2", "u1").await;
    l.self_test_lift(SCOPE, "10.0.0.2", "u2").await;
    let e = proved(&l, SCOPE, "10.0.0.2", "u1").await.err().unwrap_or_default();
    assert!(e.contains("still refuses"), "{e}");
}

#[tokio::test]
async fn the_proof_spends_no_flood_try_of_the_browser() {
    // A flood guard of one try a minute: the administrator's sign-in after the clean-up still has its try.
    let l = limiter(1);
    locked(&l, "10.0.0.1", "u1").await;
    let lifted = lift(Some(&l), SCOPE, Some("10.0.0.1"), "u1").await;
    assert!(lifted.is_ok(), "{lifted:?}");
    assert!(l.flood("10.0.0.1").is_ok(), "the proof used the browser's flood try");
}

#[tokio::test]
async fn a_local_server_without_the_browsers_address_fails_the_clean_up() {
    let l = limiter(1000);
    locked(&l, "10.0.0.1", "u1").await;
    let lifted = lift(Some(&l), SCOPE, None, "u1").await;
    let e = lifted.err().unwrap_or_default();
    assert!(e.contains("not lifted") && e.contains("address"), "{e}");
    assert!(l.check_person(SCOPE, "u1").await.is_err(), "nothing was lifted");
}

#[tokio::test]
async fn a_remote_run_reports_that_the_address_is_still_counted() {
    let free = PER_IP.free;
    let said = lift(None, SCOPE, Some("203.0.113.7"), "u1").await.unwrap_or_default();
    assert!(said.contains("203.0.113.7 is still counted"), "{said}");
    assert!(said.contains("keeps this run's wrong tries for one hour"), "{said}");
    assert!(said.contains(&format!("{} wrong tries in one hour lock it", free + 1)), "{said}");
    let unknown = lift(None, SCOPE, None, "u1").await.unwrap_or_default();
    assert!(unknown.contains("the browser's address is still counted"), "{unknown}");
}
