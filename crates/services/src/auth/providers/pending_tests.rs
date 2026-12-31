//! The code that finishes a provider sign-in waiting for its second factor (`pending.rs`, issues #749 and #753).
//!
//! Closest tests: the two-factor sign-in tests in `twofactor/more_tests.rs`, which set up Ann with two-factor on the same
//! way. They test the two-factor module through a password sign-in and never reach a waiting provider ticket; a waiting
//! sign-in is this module's own behaviour, so its test sits beside it and uses their helpers.
//!
//! The tests of issue #753 (a ticket that leads nowhere counts for the address) are closest to
//! `wrong_codes_follow_the_person_and_unknown_tickets_stay_with_the_address` in `crates/server/tests/provider_factor_limits.rs`.
//! That one runs on the database, where deleting a person deletes their tickets too, so a ticket that outlives its person
//! (a deletion between the look-up of the ticket and of the person) cannot be made there.

use crate::auth::account_lock_tests::from_ip;
use crate::auth::security_tests::with_ann;
use crate::auth::session::Tokens;
use crate::auth::twofactor::support::{ann_enrolled, forget_step, from, now_code};
use crate::testing::actions;
use crate::testing::Fakes;
use crate::Services;
use headla_core::*;
use headla_db::Purpose;

/// A ticket of Ann's for `purpose`, with the payload a provider sign-in gives it (`method|remember`).
async fn ticket(s: &Services, purpose: Purpose, payload: &str) -> String {
    match s.auth.one_time.ticket("u1", purpose, payload).await {
        Ok(t) => t,
        Err(e) => panic!("no ticket: {e:?}"),
    }
}

/// Finish the waiting sign-in of `ticket` with `code`.
async fn finish(s: &Services, ticket: &str, code: &str) -> ApiResult<Tokens> {
    s.auth.finish_pending(ticket, code, from()).await
}

/// How many failed sign-ins of Ann's are recorded.
fn failed(f: &Fakes) -> usize {
    actions(&f.log)
        .iter()
        .filter(|a| a.as_str() == "login_failed users u1")
        .count()
}

#[tokio::test]
async fn a_waiting_sign_in_ends_only_with_its_own_ticket_and_the_right_code() {
    let (s, f, _me, secret) = ann_enrolled().await;
    let waiting = ticket(&s, Purpose::Pending, "github|0").await;
    let blank = finish(&s, &waiting, "  ").await;
    assert!(
        matches!(blank, Err(ApiError::OtpRequired)),
        "{:?}",
        blank.err()
    );
    assert_eq!(failed(&f), 0, "a missing code is no failure");
    let wrong = finish(&s, &waiting, "000000").await;
    assert!(
        matches!(wrong, Err(ApiError::InvalidOtp)),
        "{:?}",
        wrong.err()
    );
    assert_eq!(
        failed(&f),
        1,
        "a wrong code is recorded as a failed sign-in"
    );
    // Another kind of ticket of the same person is no waiting sign-in, even with the right code.
    let fresh = ticket(&s, Purpose::Fresh, "github").await;
    let other = finish(&s, &fresh, &now_code(&secret)).await;
    assert!(
        matches!(other, Err(ApiError::InvalidToken)),
        "{:?}",
        other.err()
    );
    let right = finish(&s, &waiting, &now_code(&secret)).await;
    let Ok(tokens) = right else {
        panic!("the right code was refused: {:?}", right.err())
    };
    assert!(!tokens.persistent, "the sign-in asked not to be kept");
    let again = finish(&s, &waiting, &now_code(&secret)).await;
    assert!(
        matches!(again, Err(ApiError::InvalidToken)),
        "the ticket is used up"
    );
    forget_step(&f);
    let kept = ticket(&s, Purpose::Pending, "github|1").await;
    let right = finish(&s, &kept, &now_code(&secret)).await;
    assert!(
        right.is_ok_and(|t| t.persistent),
        "the sign-in asked to be kept"
    );
}

#[tokio::test]
async fn a_ticket_of_a_deleted_person_counts_for_the_address() {
    let (s, f) = with_ann().await;
    let ticket = s
        .auth
        .one_time
        .ticket("u1", Purpose::Pending, "google|0")
        .await
        .unwrap();
    f.users.users.lock().unwrap().retain(|u| u.id != "u1");
    let ip = "10.7.0.1";
    for i in 0..PER_EMAIL.free {
        let r = s.auth.finish_pending(&ticket, "000000", from_ip(ip)).await;
        assert!(matches!(r, Err(ApiError::InvalidToken)), "try {i}: {r:?}");
    }
    let locked = s.auth.finish_pending(&ticket, "000000", from_ip(ip)).await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "the address is locked: {locked:?}"
    );
    let elsewhere = s
        .auth
        .finish_pending(&ticket, "000000", from_ip("10.7.0.2"))
        .await;
    assert!(
        matches!(elsewhere, Err(ApiError::InvalidToken)),
        "another address keeps its own count: {elsewhere:?}"
    );
}

/// A one-time ticket of another purpose (here a password reset of a real person) is no waiting sign-in: it is refused as an
/// unknown ticket, counts one failure for the address on every try, and nothing for the person. A real waiting ticket of the
/// same person is still read (it asks for the code), so the purpose check is proven both ways (mutation testing, issue #753).
///
/// Closest existing test: `a_waiting_sign_in_ends_only_with_its_own_ticket_and_the_right_code` above, which already sends a
/// ticket of another purpose once. It counts wrong codes from one address on the same waiting ticket, so the address's count
/// there cannot show what the other ticket alone added; this test needs its own addresses and a run up to the lock.
#[tokio::test]
async fn a_ticket_of_another_purpose_counts_for_the_address_only() {
    let (s, _f) = with_ann().await;
    let reset = s
        .auth
        .one_time
        .ticket("u1", Purpose::Reset, "")
        .await
        .unwrap();
    let ip = "10.7.1.1";
    for i in 0..PER_EMAIL.free {
        let r = s.auth.finish_pending(&reset, "000000", from_ip(ip)).await;
        assert!(matches!(r, Err(ApiError::InvalidToken)), "try {i}: {r:?}");
    }
    let locked = s.auth.finish_pending(&reset, "000000", from_ip(ip)).await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "each try counted one failure for the address: {locked:?}"
    );
    // "pending" is the private scope of the waiting sign-in in `engine.rs`.
    let person = s.auth.limiter.check_person("pending", "u1").await;
    assert!(person.is_ok(), "nothing counted for the person: {person:?}");
    let pending = s.auth.one_time.ticket("u1", Purpose::Pending, "google|0");
    let pending = pending.await.unwrap();
    let read = s
        .auth
        .finish_pending(&pending, "", from_ip("10.7.1.2"))
        .await;
    assert!(
        matches!(read, Err(ApiError::OtpRequired)),
        "a real waiting ticket is read and asks for the code: {read:?}"
    );
}
