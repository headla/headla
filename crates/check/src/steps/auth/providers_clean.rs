//! What the step `sign-in-providers` (`providers.rs`) leaves behind, and how it goes (issues #729 and #865): the account the
//! sign-up makes, under its fixed address, and the count of the wrong password the step gives on purpose. The count is forgotten for
//! the browser's address and for the administrator, so a later step's dialog starts from none; when that cannot run, the report
//! says so. A file of its own because `providers.rs` is at the length limit.

use crate::target::{Request, Target};
use headla::libs::services::auth::REAUTH_SCOPE;

/// The address the provider signs the newcomer up under.
pub(super) const NEWCOMER: &str = "e2e-signup@example.com";

/// The account the sign-up makes, under its fixed address.
pub(super) const NAMES: crate::clean::Names<'static> = crate::clean::Names {
    users: &[NEWCOMER],
    ..crate::clean::Names::NONE
};

/// Forget the re-authentication count of the wrong password, as the admin `token`: the browser's address (this machine, by either
/// name) and the administrator. The address is forgotten even when the administrator cannot be read. Gives a note for the report
/// when a count could not be forgotten, else nothing.
pub(super) async fn forget_wrong_try(t: &Target, token: &str) -> String {
    let Some(local) = t.local() else {
        return "; the count of the wrong password was not cleared: the server runs in another process".into();
    };
    let me = t.call(Request::new("GET", "/users/me").token(Some(token))).await;
    let id = me.data()["id"].as_str().map(str::to_owned);
    let limiter = local.services.auth.limiter();
    for ip in ["127.0.0.1", "::1"] {
        match &id {
            Some(id) => limiter.self_test_lift(REAUTH_SCOPE, ip, id).await,
            None => limiter.self_test_forget_address(REAUTH_SCOPE, ip).await,
        }
    }
    match id {
        Some(_) => String::new(),
        None => format!(
            "; the address's count of the wrong password was cleared, the administrator's was not: the administrator could \
             not be read ({})",
            me.status
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla::libs::core::{PER_EMAIL, PER_IP};

    // The closest test is `a_missing_or_empty_height_fails_and_the_tolerance_is_one_pixel` (`providers.rs`); it cannot be extended,
    // because it reads measured heights. Against a server in another process the count cannot be forgotten, and the note says so.
    #[tokio::test]
    async fn the_report_says_when_the_count_of_the_wrong_password_could_not_be_cleared() {
        let remote = Target::Remote("http://127.0.0.1:9".into());
        let note = forget_wrong_try(&remote, "token").await;
        assert_eq!(note, "; the count of the wrong password was not cleared: the server runs in another process");
    }

    // The closest test is the one above; it cannot be extended, because it needs no server. The administrator's own count is
    // forgotten too, not only the address's: a step that fails between the wrong and the right password leaves both (issue #865).
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis); the cloud runs it"]
    async fn the_wrong_password_is_forgotten_for_the_address_and_the_administrator() {
        let (t, _) = crate::runner::local().await.unwrap();
        let token = t.admin_token().await.unwrap();
        let me = t.call(Request::new("GET", "/users/me").token(Some(&token))).await;
        let id = me.data()["id"].as_str().unwrap().to_string();
        let limiter = t.local().unwrap().services.auth.limiter();
        for _ in 0..=PER_EMAIL.free.max(PER_IP.free) {
            limiter.failed_in(REAUTH_SCOPE, "127.0.0.1", &id).await;
        }
        assert!(limiter.check_person(REAUTH_SCOPE, &id).await.is_err(), "the count locks the administrator");
        assert!(limiter.check_address(REAUTH_SCOPE, "127.0.0.1").await.is_err(), "the count locks the address");
        // The administrator cannot be read (a token the server does not know): the address is forgotten all the same, and the
        // note says the administrator's count stays (review of #865).
        let note = forget_wrong_try(&t, "not-a-token").await;
        assert!(note.contains("the administrator's was not"), "{note}");
        assert!(limiter.check_address(REAUTH_SCOPE, "127.0.0.1").await.is_ok(), "the address's count is forgotten: {note}");
        assert!(limiter.check_person(REAUTH_SCOPE, &id).await.is_err(), "the administrator's count stays");
        assert_eq!(forget_wrong_try(&t, &token).await, "");
        assert!(limiter.check_person(REAUTH_SCOPE, &id).await.is_ok(), "the administrator's count is forgotten");
        assert!(limiter.check_in(REAUTH_SCOPE, "127.0.0.1", &id).await.is_ok(), "the address's count is forgotten");
    }
}
