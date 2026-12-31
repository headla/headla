//! How long one request waits for the turns of its passwords, and what it hashes at all (issue #1607).
//!
//! The closest tests are those of `password_turns_tests.rs`: there other work holds every turn from the start, so the first hash of a
//! request is refused. Here a request gets some of its turns, and the turns fill up behind them.

use super::turns_tests::{turns, BUSY, TRIES};
use super::*;
use crate::auth::twofactor::support::{
    ann, ann_enrolled, field_of, from, now_code, with_ann, PASSWORD,
};
use std::future::Future;
use tokio::time::{sleep, Instant};

/// What `call` answers when it gets `n` turns and no more. Before each of them other work holds the only turn for `pause`, and
/// after the last one for good. The clock is the test's own, so the waits take no time.
async fn with_turns<T>(n: usize, pause: Duration, call: impl Future<Output = T>) -> T {
    let turns = turns(1);
    let mut held = turns.clone().acquire_owned().await;
    tokio::time::pause();
    let call = OWN_TURNS.scope(turns.clone(), call);
    let others = async {
        for _ in 0..n {
            sleep(pause).await;
            // The call waits first; the other work stands behind it before it gives the turn away.
            let next = turns.clone().acquire_owned();
            let give = async {
                sleep(Duration::from_millis(1)).await;
                drop(held);
            };
            (held, ()) = tokio::join!(next, give);
        }
        std::future::pending::<T>().await
    };
    let answer = tokio::select! {
        answer = call => answer,
        never = others => never,
    };
    tokio::time::resume();
    answer
}

const SOON: Duration = Duration::from_millis(5);

#[tokio::test]
async fn a_request_waits_ten_seconds_for_all_its_hashes_together() {
    with_turns(9, Duration::from_secs(4), async {
        let started = Instant::now();
        let waited = || started.elapsed().as_secs();
        crate::in_request(async {
            for so_far in [4, 8] {
                assert!(hash_password("one").await.is_ok());
                assert_eq!(waited(), so_far);
            }
            assert_eq!(hash_password("one").await, Err(BUSY));
            assert_eq!(waited(), 10);
            assert_eq!(verify_password("one", "a hash").await, Err(BUSY));
            assert_eq!(waited(), 10, "the request has no time left");
        })
        .await;
        // The next request has ten seconds of its own.
        let next = crate::in_request(hash_password("one")).await;
        assert!(next.is_ok(), "{next:?}");
    })
    .await;
}

/// Turns fill up behind the password check, when only the new codes still have to be hashed (the code of the app needs no turn).
#[tokio::test]
async fn new_codes_that_wait_too_long_use_no_code_up() {
    let (s, f, me, secret) = ann_enrolled().await;
    let code = now_code(&secret);
    let user = f.users.users.lock().map(|u| u[0].clone()).expect("Ann");
    let renewed = with_turns(1, SOON, s.two_factor.new_codes(&me, PASSWORD, &code)).await;
    assert_eq!(renewed.err(), Some(BUSY));
    let kept = s.auth.verifier.accept(&user, &code).await;
    assert_eq!(kept, Ok(true), "the code still works");
}

#[tokio::test]
async fn a_wrong_code_is_refused_before_new_codes_are_hashed() {
    let (s, _f, me, _) = ann_enrolled().await;
    // The password takes one turn, and a recovery code one for each code that is stored; an eleventh or twelfth would not come.
    for (wrong, needed) in [("000000", 1), ("abcd-ef01-2345", 11)] {
        let renewed = s.two_factor.new_codes(&me, PASSWORD, wrong);
        let refused = with_turns(needed, SOON, renewed).await;
        assert_eq!(field_of(refused).as_deref(), Some("code"), "{wrong}");
    }
}

#[tokio::test]
async fn a_new_password_whose_hash_waits_too_long_changes_and_counts_nothing() {
    const NEW: &str = "a different one 42";
    let (s, f) = with_ann(false).await;
    let me = ann(&s).await;
    let written = || f.log.lock().map(|l| l.len()).ok();
    let before = written();
    for i in 0..TRIES {
        // The turn of the current password comes, the one of the new password does not.
        let changed = with_turns(1, SOON, s.auth.change_password(&me, PASSWORD, NEW)).await;
        assert_eq!(changed.err(), Some(BUSY), "try {i}");
    }
    assert_eq!(written(), before, "nothing is recorded");
    let login = |password| s.auth.login("ann@example.com", password, from());
    assert!(login(PASSWORD).await.is_ok(), "the old password works");
    assert_eq!(login(NEW).await.err(), Some(ApiError::InvalidCredentials));
    // Every free wrong try is still there, and the right password after them.
    for i in 1..PER_EMAIL.free {
        let wrong = s.auth.change_password(&me, "not it", NEW).await;
        let field = field_of(wrong);
        assert_eq!(field.as_deref(), Some("current_password"), "wrong {i}");
    }
    let changed = s.auth.change_password(&me, PASSWORD, NEW).await;
    assert!(changed.is_ok(), "no try was counted: {:?}", changed.err());
}
