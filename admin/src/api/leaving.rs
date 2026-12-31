//! Which requests the browser finishes although the page that sent them is left or reloaded (issues #344 and #1298). The server replaces
//! the refresh cookie of the session when it answers a renewal, a changed password and every other change that renews the caller's own
//! session. When such an answer is lost with its page, the next page sends the replaced cookie and is signed out.

use super::cookie_turn::waits_for_renewal;
use serde_json::Value;

/// The longest body (bytes) of a request that outlives its page. A browser refuses a `keepalive` request when the bodies of all those on
/// their way pass 64 KiB (Fetch Standard, "HTTP-network-or-cache fetch"), so a longer body is sent as an ordinary request instead of not
/// at all. The rest is left for a save of the preferences sent beside it.
const LONGEST_BODY: usize = 48 * 1024;

/// Is this request finished when its page is left? The ones that replace the refresh cookie are; a sign-in and a sign-out are not: a page
/// left before their answer has no session to lose. The theme choice is shown at once and saved after (issue #418), so its save must also
/// reach the account when the page is reloaded right after the choice.
pub(super) fn outlives_the_page(method: &str, path: &str, body: Option<&Value>) -> bool {
    let starts_or_ends = matches!(path, "/auth/login" | "/auth/pending" | "/auth/logout");
    let replaces_cookie = waits_for_renewal(method, path) && !starts_or_ends;
    (replaces_cookie || path == "/users/me/preferences")
        && body.is_none_or(|body| body.to_string().len() <= LONGEST_BODY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_what_replaces_the_cookie_of_the_session_and_the_theme_save_outlive_the_page() {
        for (method, path) in [
            ("POST", "/auth/refresh"),
            // Each of these gives the caller's own session a new cookie (issue #1298).
            ("POST", "/auth/password/change"),
            ("POST", "/auth/2fa/enable"),
            ("POST", "/auth/2fa/disable"),
            ("POST", "/auth/2fa/codes"),
            ("PATCH", "/users/u1"),
            ("PATCH", "/users/me"),
            ("DELETE", "/roles/r1"),
            // A theme is shown at once and saved after (issue #418): a reload right after the choice must not drop the save.
            ("PATCH", "/users/me/preferences"),
        ] {
            assert!(outlives_the_page(method, path, None), "{method} {path}");
        }
        for (method, path) in [
            ("POST", "/auth/login"),
            ("POST", "/auth/pending"),
            ("POST", "/auth/logout"),
            ("GET", "/users/me"),
            ("GET", "/items/articles"),
            ("PATCH", "/items/articles/1"),
            ("PATCH", "/roles/r1"),
        ] {
            assert!(!outlives_the_page(method, path, None), "{method} {path}");
        }
    }

    // The closest test is `only_what_replaces_the_cookie_of_the_session_and_the_theme_save_outlive_the_page` above; it cannot be
    // extended, because it is about the address of a request, and this is about the size of its body.
    #[test]
    fn a_body_the_browser_would_refuse_to_keep_alive_is_sent_as_an_ordinary_request() {
        // As JSON text the body is two quotes longer than its letters.
        let kept = |letters: usize| {
            outlives_the_page("PATCH", "/users/u1", Some(&json!("a".repeat(letters))))
        };
        assert!(kept(49_150), "49152 bytes, together with the quotes");
        assert!(!kept(49_151));
    }
}
