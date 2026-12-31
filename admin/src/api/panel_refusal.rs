//! A person whose roles may not use the admin (issue #1252): the server refuses their browser session with a 403 at the sign-in, at the
//! renewal and, through a provider, with `sign_in_error=no_admin`. The sign-in page says the same sentence for all three, in the
//! language of the admin (the server's own words are English). The API itself stays open to them, so only the browser is told.
//!
//! A person who is sent to the sign-in page reads one reason there (`WHY`), whether a renewal or a provider's sign-in was refused, and
//! a new sign-in forgets it (issue #1334).

use super::refused::Refused;
use super::typed::Refusal;
use crate::i18n::{bundle, t};
use dioxus::prelude::{GlobalSignal, Signal};
use headla_wire::providers::NO_ADMIN;

/// The problem code of a 403.
pub const FORBIDDEN: &str = "PERMISSION_DENIED";

/// Why the person is at the sign-in page, as a `sign_in_error` code: set after a renewal or a provider's sign-in was refused, and shown
/// until the next sign-in starts.
pub static WHY: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Does a refusal with this problem `code` and `message` mean "may not use the admin"? The server says it in English, word for word as
/// the English message of the admin (`crates/services/src/auth/panel.rs`; a test holds both). A 403 of the sign-in or the renewal has
/// other causes too (a role limited to some networks, a failed cross-site check) that read differently, so the sentence tells them apart.
pub fn is_refusal(code: &str, message: &str) -> bool {
    code == FORBIDDEN && bundle::english().format_in("en", "auth-panel-refused", &[]) == message
}

/// What the sign-in page says.
pub fn message() -> String {
    t!("auth-panel-refused")
}

/// What a refused sign-in says: the sentence of the admin for this refusal, the server's own message for any other.
pub fn login_error(r: &Refusal) -> String {
    if is_refusal(&r.code, &r.message) {
        message()
    } else {
        r.message.clone()
    }
}

/// A refused sign-in as a form reads it: its `code`, and what to show.
pub fn refused(r: &Refusal) -> Refused {
    Refused {
        code: r.code.clone(),
        ..Refused::plain(login_error(r))
    }
}

/// Does a sign-in that failed with `code` say that something typed is wrong? Not a 403: the password (and the code) was right, and the
/// person is refused for another reason.
pub fn typed_wrong(code: &str) -> bool {
    code != FORBIDDEN
}

/// Remember that the session was refused, so the sign-in page says why.
pub fn mark() {
    landed(NO_ADMIN.into());
}

/// Remember the `sign_in_error` a provider's sign-in ended with. It takes the place of an earlier reason: it is what the person just did.
pub fn landed(code: String) {
    *WHY.write() = Some(code);
}

/// Forget it: the person signs in again.
pub fn clear() {
    *WHY.write() = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::fake;
    use serde_json::json;

    /// The closest test is `a_renewal_refused_for_the_admin_ends_the_session_and_says_why` (`renewal_tests.rs`); it cannot be extended,
    /// because it sends a renewal, and this reads the one reason the sign-in page draws and what a new sign-in does to it (issue #1334).
    #[test]
    fn the_sign_in_page_has_one_reason_and_a_new_sign_in_forgets_it() {
        let forbidden =
            json!({"code": "PERMISSION_DENIED", "detail": "This account may not use the admin."});
        let done = fake::run(|st| {
            mark();
            let renewal = WHY();
            landed("refused".into());
            let both = WHY();
            fake::answer(403, forbidden);
            async move {
                let refused = st.sign_in(("a@b.c", "pw"), None, true).await.err();
                (renewal, both, refused.map(|r| (r.code, r.message)), WHY())
            }
        });
        let (renewal, both, refused, after) = done.unwrap_or_default();
        assert_eq!(renewal.as_deref(), Some("no_admin"));
        assert_eq!(
            both.as_deref(),
            Some("refused"),
            "what the person just did wins over the session of before"
        );
        assert_eq!(refused, Some((FORBIDDEN.into(), message())));
        assert!(!typed_wrong(FORBIDDEN), "the password was right");
        assert!(typed_wrong("INVALID_CREDENTIALS"));
        assert!(typed_wrong(""), "an empty box has no code");
        assert_eq!(after, None, "the form says why, and nothing else does");
    }
}
