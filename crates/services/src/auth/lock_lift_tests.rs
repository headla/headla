//! Every way a lock is lifted is logged (review of issue #412): a new password set by an administrator or by the
//! person lifts the lock and writes `account_unlocked`; a new password of an account that is not locked writes none;
//! an administrator's unlock of an account that does not exist is "not found".
//!
//! Closest existing test: `account_lock_tests.rs` (`a_reset_with_a_new_password_lifts_the_lock_and_is_logged` and
//! `an_administrator_lifts_the_lock_and_it_is_logged`, whose helpers are reused here). It is not extended because
//! it is at the 300-line limit with its own cases.

use super::account_lock_tests::{ann_row, count_directly, from_ip, superuser, PASSWORD};
use super::security_tests::{caller, with_ann, NEW_PASSWORD};
use crate::testing::actions;
use crate::users::{OwnSession, UserPatch};
use headla_core::*;

const UNLOCKED: &str = "account_unlocked users u1";

fn new_password() -> UserPatch {
    UserPatch {
        first_name: None,
        last_name: None,
        email: None,
        password: Some(NEW_PASSWORD.into()),
        roles: None,
        status: None,
    }
}

#[tokio::test]
async fn an_administrators_new_password_lifts_the_lock_and_it_is_logged() {
    let (s, f) = with_ann().await;
    count_directly(&s, &f, 10).await;
    let done = s.users.update("u1", &new_password(), &superuser()).await;
    assert_eq!(done, Ok(OwnSession::Kept));
    assert_eq!(ann_row(&f).locked_until, 0);
    assert!(actions(&f.log).contains(&UNLOCKED.to_string()));
}

#[tokio::test]
async fn a_new_password_of_an_account_that_is_not_locked_logs_no_lift() {
    let (s, f) = with_ann().await;
    let done = s.users.update("u1", &new_password(), &superuser()).await;
    assert_eq!(done, Ok(OwnSession::Kept));
    assert!(!actions(&f.log).contains(&UNLOCKED.to_string()));
}

#[tokio::test]
async fn the_persons_own_new_password_lifts_the_lock_and_it_is_logged() {
    let (s, f) = with_ann().await;
    let signed_in = s
        .auth
        .login("ann@example.com", PASSWORD, from_ip("10.6.0.1"))
        .await;
    let token = signed_in.map(|t| t.access_token).unwrap_or_default();
    let me = caller(&s, &token).await.unwrap_or_else(|_| Caller::anon());
    count_directly(&s, &f, 10).await;
    let changed = s.auth.change_password(&me, PASSWORD, NEW_PASSWORD).await;
    crate::testing::assert_renewed(&changed);
    assert_eq!(ann_row(&f).locked_until, 0);
    assert!(actions(&f.log).contains(&UNLOCKED.to_string()));
}

#[tokio::test]
async fn unlocking_an_account_that_does_not_exist_is_not_found() {
    let (s, _f) = with_ann().await;
    let missing = s.users.unlock("nobody", &superuser()).await;
    assert!(matches!(missing, Err(ApiError::NotFound(_))), "{missing:?}");
}
