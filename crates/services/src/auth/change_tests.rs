//! Changing your own password, with fake repositories: a right current password clears the person's wrong ones (issue #631), a
//! renewal of the same session between the save and the new tokens does not fail the change (issue #741), a renewal that fails
//! after the save ends the session instead of failing the change (issue #748), and a locked caller is refused before anybody is
//! read (issue #752).

use crate::auth::security_tests::{ann_in_two, ann_signed_in, caller, ended, with_ann};
use crate::auth::security_tests::{NEW_PASSWORD, PASSWORD};
use crate::testing::refused_unread;
use headla_core::*;

/// Issue #631. Closest test: `too_many_wrong_current_passwords_are_slowed_down` (security tests), which only counts wrong ones;
/// that file is at 277 lines, so this test of a right one between two rounds lives here.
#[tokio::test]
async fn a_right_current_password_clears_the_wrong_ones_before_it() {
    let (s, _, me, _) = ann_signed_in().await;
    let wrong = || {
        s.auth
            .change_password(&me, "wrong wrong wrong", NEW_PASSWORD)
    };
    // The right one takes the last free attempt (issue #749).
    for i in 0..PER_EMAIL.free - 1 {
        let field = wrong()
            .await
            .err()
            .map(|e| e.field_errors()[0].field.clone());
        assert_eq!(field.as_deref(), Some("current_password"), "wrong one {i}");
    }
    crate::testing::assert_renewed(&s.auth.change_password(&me, PASSWORD, NEW_PASSWORD).await);
    for i in 0..PER_EMAIL.free {
        let r = wrong().await;
        assert!(
            matches!(&r, Err(ApiError::Invalid(_))),
            "wrong one {i} after the change: {:?}",
            r.err()
        );
    }
}

/// Issue #741. Closest test: `changing_the_password_ends_the_other_sessions_and_keeps_this_one` (security tests), which changes the
/// password with nothing in between; that file is at 279 lines, so the renewal between the save and the rotation lives here.
#[tokio::test]
async fn a_renewal_of_the_same_session_between_the_save_and_the_new_tokens_does_not_fail_the_change(
) {
    let (s, f, me, mine) = ann_signed_in().await;
    let (saved, go) = f.users.pause_after_update();
    let change = s.auth.change_password(&me, PASSWORD, NEW_PASSWORD);
    let between = async {
        saved.notified().await;
        let renewed = s.auth.refresh(&mine.refresh_token).await;
        go.notify_one();
        renewed
    };
    // A change that ends before its save fails the test, it does not hang it.
    let both = async { tokio::join!(change, between) };
    let both = tokio::time::timeout(std::time::Duration::from_secs(30), both).await;
    let (changed, renewed) = both.expect("the change was saved and answered in time");
    assert!(renewed.is_ok(), "the renewal between: {:?}", renewed.err());
    let Ok(crate::auth::SessionAfterSave::Renewed(changed)) = changed else {
        panic!("the change failed or ended the session: {changed:?}")
    };
    assert!(caller(&s, &changed.access_token).await.is_ok());
    let next = s.auth.refresh(&changed.refresh.refresh_token).await;
    assert!(next.is_ok(), "the new refresh token: {:?}", next.err());
}

/// Issue #752. Closest test: `too_many_wrong_current_passwords_are_slowed_down` (security tests), which locks the person the same
/// way; that file is at 293 lines, so the count of reads and the removed person live here.
#[tokio::test]
async fn a_locked_caller_of_a_password_change_causes_no_user_read() {
    let (s, f, me, _) = ann_signed_in().await;
    for _ in 0..=PER_EMAIL.free {
        let r = s.auth.change_password(&me, "wrong wrong", NEW_PASSWORD);
        assert!(r.await.is_err(), "a wrong current password was accepted");
    }
    let change = s.auth.change_password(&me, PASSWORD, NEW_PASSWORD);
    refused_unread(&f, "u1", change).await;
}

/// Issue #748. Closest test: `a_renewal_of_the_same_session_between_the_save_and_the_new_tokens_does_not_fail_the_change` above,
/// which needs the renewal to succeed; here the rotation fails, so the answer and the session's end are checked instead.
#[tokio::test]
async fn a_failed_renewal_after_the_save_ends_the_session_and_keeps_the_new_password() {
    failed_renewal_ends_the_session(false).await;
}

/// Issue #786. Closest test: `a_failed_renewal_after_the_save_ends_the_session_and_keeps_the_new_password` above, which lets the
/// row of the ended session be removed; here removing it fails too, so the session must end another way. That test keeps the
/// plain path covered, so both share [`failed_renewal_ends_the_session`].
#[tokio::test]
async fn a_failed_renewal_whose_row_cannot_be_removed_still_ends_the_session() {
    failed_renewal_ends_the_session(true).await;
}

/// A password change whose renewal fails after the save (and, with `no_delete`, whose session rows cannot be removed either):
/// the answer says the session ended, both sessions are over and the new password signs in.
async fn failed_renewal_ends_the_session(no_delete: bool) {
    use std::sync::atomic::Ordering::SeqCst;
    let (s, f) = with_ann().await;
    let (me, mine, other) = ann_in_two(&s).await;
    f.sessions.fail_rotate.store(true, SeqCst);
    f.sessions.fail_delete.store(no_delete, SeqCst);
    let changed = s.auth.change_password(&me, PASSWORD, NEW_PASSWORD).await;
    assert!(
        matches!(changed, Ok(crate::auth::SessionAfterSave::Ended)),
        "a saved change answers an ended session: {changed:?}"
    );
    f.sessions.fail_rotate.store(false, SeqCst);
    f.sessions.fail_delete.store(false, SeqCst);
    ended(&s, &mine).await;
    ended(&s, &other).await;
    let origin = crate::auth::security_tests::from("Firefox");
    let signed = s.auth.login("ann@example.com", NEW_PASSWORD, origin).await;
    assert!(
        signed.is_ok(),
        "the new password was saved: {:?}",
        signed.err()
    );
}
