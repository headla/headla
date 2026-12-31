//! The message of an account lock (review of issue #412): it goes only to an active account, it counts against the
//! reset limit of the address (so locking an account again and again does not flood its owner), and it is the lock's
//! own message, logged with the lock and not as a reset nobody asked for.
//!
//! Closest existing test: `account_lock_tests.rs` (`a_lock_sends_the_owner_a_lock_message_with_a_reset_link`, whose
//! helpers are reused here). It is not extended because it is at the 300-line limit with its own cases.

use super::account_lock_tests::{ann_row, count_directly, set_lock};
use super::security_tests::with_ann;
use crate::testing::{actions, AT};

/// The lock messages queued so far.
fn lock_mails(f: &crate::testing::Fakes) -> usize {
    let queued = f.outbox.queued();
    queued.iter().filter(|(_, t)| t == "account_locked").count()
}

#[tokio::test]
async fn an_account_that_is_not_active_is_locked_but_gets_no_message() {
    for status in ["invited", "suspended"] {
        let (s, f) = with_ann().await;
        if let Ok(mut users) = f.users.users.lock() {
            users.iter_mut().for_each(|u| u.status = status.into());
        }
        count_directly(&s, &f, 10).await;
        assert!(ann_row(&f).locked_until > 0, "{status}: still locked");
        assert_eq!(f.outbox.queued(), [], "{status}: no message of any kind");
        assert!(actions(&f.log).contains(&"account_locked users u1".to_string()));
    }
}

#[tokio::test]
async fn locking_an_account_again_and_again_stops_at_the_reset_limit() {
    let (s, f) = with_ann().await;
    for _ in 0..8 {
        count_directly(&s, &f, 10).await;
        set_lock(&f, AT as i64 - 1);
    }
    // The reset limit of one email lets 6 requests through before it waits (`PER_EMAIL`: 5 free, then a wait).
    assert_eq!(lock_mails(&f), 6, "{:?}", f.outbox.queued());
    let locks = actions(&f.log);
    let n = locks
        .iter()
        .filter(|a| a.starts_with("account_locked"))
        .count();
    assert_eq!(n, 8, "every lock is still logged");
}
