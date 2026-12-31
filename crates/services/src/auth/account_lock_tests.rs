//! The account lock (issue #283) with fake repositories: failures are counted on the account whatever the address,
//! the failure that reaches the limit locks it for the settings' minutes, a locked account answers like a wrong
//! password, the lock ends on time, a reset link lifts it, and an administrator may lift it and log it.
//!
//! Closest existing tests: `security_tests.rs` (the sign-in fixture `with_ann` and `from`, reused here) and
//! `recovery_tests.rs` (the reset link). They are not extended, because each would pass the 300-line limit and
//! these cases need the fake clock at a fixed time (`AT`) with locks set in the fake repository.

use super::security_tests::{from, with_ann, NEW_PASSWORD};
use crate::testing::{actions, Fakes, AT};
use crate::Services;
use headla_core::*;

pub(super) const PASSWORD: &str = "open sesame please";
const MINUTES_15: i64 = 900;

/// The account of Ann as the fake stores it.
pub(super) fn ann_row(f: &Fakes) -> User {
    let users = f.users.users.lock().map(|u| u.clone()).unwrap_or_default();
    users.into_iter().find(|u| u.id == "u1").unwrap_or_default()
}

/// `n` failed sign-ins counted on Ann's account (the address and email limits are left alone, as they only
/// refuse the attempts of one address or one email after 5 tries and would stop the count at 6).
pub(super) async fn count_directly(s: &Services, f: &Fakes, n: u32) {
    for _ in 0..n {
        s.auth
            .count_failed_sign_in(&ann_row(f), &from_ip("10.5.5.5"))
            .await;
    }
}

/// Ann with `n` wrong passwords through the sign-in, each from another address.
async fn wrong_tries(s: &Services, n: u32) {
    for i in 0..n {
        let ip = format!("10.5.0.{}", i % 250);
        let r = s
            .auth
            .login("ann@example.com", "not the password", from_ip(&ip))
            .await;
        assert!(r.is_err(), "try {i}");
    }
}

pub(super) fn from_ip(ip: &str) -> crate::auth::Origin {
    crate::auth::Origin {
        ip: Some(ip.into()),
        ..from("")
    }
}

#[tokio::test]
async fn wrong_passwords_count_on_the_account_from_any_address() {
    let (s, f) = with_ann().await;
    wrong_tries(&s, 3).await;
    assert_eq!(ann_row(&f).failed_sign_ins, 3);
    assert_eq!(ann_row(&f).locked_until, 0, "3 is under the default of 10");
}

#[tokio::test]
async fn the_failure_that_reaches_the_limit_locks_the_account_for_fifteen_minutes() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 9).await;
    assert_eq!(ann_row(&f).locked_until, 0, "nine failures do not lock");
    count_directly(&s, &f, 1).await;
    assert_eq!(ann_row(&f).locked_until, AT as i64 + MINUTES_15);
    assert!(actions(&f.log).contains(&"account_locked users u1".to_string()));
}

#[tokio::test]
async fn a_locked_account_refuses_the_right_password_with_the_answer_of_a_wrong_one() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let wrong = s
        .auth
        .login("ann@example.com", "not the password", from_ip("10.9.9.9"))
        .await;
    let right = s
        .auth
        .login("ann@example.com", PASSWORD, from_ip("10.9.9.8"))
        .await;
    assert_eq!(wrong.err(), Some(ApiError::invalid_credentials()));
    assert_eq!(right.err(), Some(ApiError::invalid_credentials()));
    assert!(actions(&f.log).contains(&"login_failed users u1".to_string()));
}

#[tokio::test]
async fn a_lock_sends_the_owner_a_lock_message_with_a_reset_link() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let queued = f.outbox.queued();
    let lock_mail = ("ann@example.com".to_string(), "account_locked".to_string());
    assert_eq!(queued, [lock_mail], "the lock's own message, not a reset");
    let link = f.outbox.last_link("account_locked").unwrap_or_default();
    assert!(link.contains("/admin/set-password#token="), "{link}");
    let log = actions(&f.log);
    assert!(
        !log.iter()
            .any(|a| a.starts_with("password_reset_requested")),
        "{log:?}"
    );
}

#[tokio::test]
async fn further_failures_of_a_locked_account_do_not_count_again() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    count_directly(&s, &f, 4).await;
    assert_eq!(ann_row(&f).failed_sign_ins, 0);
    assert_eq!(ann_row(&f).locked_until, AT as i64 + MINUTES_15);
}

#[tokio::test]
async fn a_lock_that_has_run_out_lets_the_right_password_in_and_counting_starts_again() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    set_lock(&f, AT as i64 - 1);
    assert!(s
        .auth
        .login("ann@example.com", PASSWORD, from_ip("10.9.9.7"))
        .await
        .is_ok());
    wrong_tries(&s, 1).await;
    assert_eq!(ann_row(&f).failed_sign_ins, 1, "the count starts again");
}

#[tokio::test]
async fn a_right_password_clears_the_failures_before_the_limit() {
    let (s, f) = with_ann().await;
    // Four: the right password takes the email's last free attempt (issue #749).
    wrong_tries(&s, 4).await;
    assert_eq!(ann_row(&f).failed_sign_ins, 4);
    assert!(s
        .auth
        .login("ann@example.com", PASSWORD, from_ip("10.9.9.6"))
        .await
        .is_ok());
    assert_eq!(ann_row(&f).failed_sign_ins, 0);
}

#[tokio::test]
async fn a_reset_with_a_new_password_lifts_the_lock_and_is_logged() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let secret = secret_of(&f);
    let done = s
        .auth
        .set_password(&secret, NEW_PASSWORD, from_ip("10.9.9.5"))
        .await;
    assert_eq!(done, Ok(()));
    assert_eq!(ann_row(&f).locked_until, 0);
    assert!(actions(&f.log).contains(&"account_unlocked users u1".to_string()));
    assert!(s
        .auth
        .login("ann@example.com", NEW_PASSWORD, from_ip("10.9.9.4"))
        .await
        .is_ok());
}

#[tokio::test]
async fn an_administrator_lifts_the_lock_and_it_is_logged() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    assert_eq!(s.users.unlock("u1", &superuser()).await, Ok(()));
    assert_eq!(ann_row(&f).locked_until, 0);
    assert_eq!(ann_row(&f).failed_sign_ins, 0);
    assert!(actions(&f.log).contains(&"account_unlocked users u1".to_string()));
}

#[tokio::test]
async fn a_caller_who_may_not_manage_users_cannot_lift_a_lock() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let refused = s.users.unlock("u1", &Caller::anon()).await;
    assert_eq!(refused, Err(ApiError::forbidden()));
    assert!(ann_row(&f).locked_until > 0, "still locked");
}

#[tokio::test]
async fn lifting_a_lock_that_is_not_there_clears_the_count_and_logs_nothing() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 4).await;
    let admin = superuser();
    assert_eq!(s.users.unlock("u1", &admin).await, Ok(()));
    assert_eq!(ann_row(&f).failed_sign_ins, 0, "the partial count goes");
    assert!(!actions(&f.log).contains(&"account_unlocked users u1".to_string()));
}

#[tokio::test]
async fn the_lock_shows_in_the_list_of_users_until_it_ends() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let admin = superuser();
    let listed = s.users.list(&[], &admin).await.unwrap_or_default();
    let ann = listed.iter().find(|u| u.user.id == "u1");
    assert_eq!(
        ann.and_then(|u| u.locked_until),
        Some(AT as i64 + MINUTES_15)
    );
    set_lock(&f, AT as i64 - 1);
    let listed = s.users.list(&[], &admin).await.unwrap_or_default();
    assert_eq!(
        listed
            .iter()
            .find(|u| u.user.id == "u1")
            .and_then(|u| u.locked_until),
        None
    );
}

/// A superuser, as the caller of an administrator's request.
pub(super) fn superuser() -> Caller {
    Caller::system(Some("admin".into()))
}

/// Set Ann's lock in the fake repository.
pub(super) fn set_lock(f: &Fakes, until: i64) {
    if let Ok(mut users) = f.users.users.lock() {
        if let Some(u) = users.iter_mut().find(|u| u.id == "u1") {
            u.locked_until = until;
        }
    }
}

/// The secret in the last reset link.
fn secret_of(f: &Fakes) -> String {
    let link = f.outbox.last_link("account_locked").unwrap_or_default();
    link.rsplit("token=").next().unwrap_or("").to_string()
}
