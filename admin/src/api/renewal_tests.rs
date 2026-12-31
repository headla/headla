//! Tests of the renewal of an access token (issue #550): a renewal only ever replaces or ends the session it was asked to renew, so
//! a request of a session that was signed out, answered after someone signed in again, never signs the new session out and is
//! never sent again in it.

// The closest test is `a_role_delete_keeps_a_new_token_and_nothing_else` (`features/access/api_tests.rs`); it cannot be extended,
// because it checks which answer of a role delete replaces the session, and these check the renewal every call shares.

use super::*;
use crate::api::client::call;
use crate::api::fake;
use serde_json::{json, Value};

pub(super) fn session(token: &str) -> Session {
    Session {
        access_token: token.into(),
    }
}

/// Renew `old` while the page holds `now`, the server answering the refresh with `status` and `body`, and `meanwhile` holding the
/// session the page has by the time the answer arrives (`Some(None)`: it was signed out): (the paths asked, what the renewal gave,
/// the session the page keeps).
fn renewed(
    now: Option<&str>,
    (status, body): (u16, Value),
    meanwhile: Option<Option<&'static str>>,
) -> (Vec<String>, Option<String>, Option<String>) {
    let now = now.map(session);
    let done = fake::run(|st| {
        st.save_session(now);
        match meanwhile {
            Some(t) => fake::answer_after(status, body, move || st.save_session(t.map(session))),
            None => fake::answer(status, body),
        }
        async move {
            let gave = renew(st, &session("old")).await.ok().flatten();
            (
                gave.map(|s| s.access_token),
                st.token().map(|s| s.access_token),
            )
        }
    });
    let (gave, kept) = done.unwrap_or_default();
    let asked = fake::asked().into_iter().map(|a| a.path).collect();
    (asked, gave, kept)
}

pub(super) fn gave(r: Result<Option<Session>, String>) -> Option<String> {
    r.ok().flatten().map(|s| s.access_token)
}

pub(super) fn token(t: &str) -> (u16, Value) {
    (200, json!({"data": {"access_token": t, "expires": 900}}))
}

pub(super) fn refused() -> (u16, Value) {
    (
        401,
        json!({"code": "INVALID_TOKEN", "detail": "Invalid token."}),
    )
}

#[test]
fn the_session_that_expired_is_renewed_or_ended() {
    let (asked, gave, kept) = renewed(Some("old"), token("fresh"), None);
    assert_eq!(asked, ["/auth/refresh"]);
    assert_eq!(
        (gave.as_deref(), kept.as_deref()),
        (Some("fresh"), Some("fresh"))
    );
    let (_, gave, kept) = renewed(Some("old"), refused(), None);
    assert_eq!(
        (gave, kept),
        (None, None),
        "a refused renewal ends the session"
    );
}

#[test]
fn a_session_signed_in_after_the_request_is_kept_and_not_renewed() {
    let (asked, gave, kept) = renewed(Some("new"), refused(), None);
    assert!(
        asked.is_empty(),
        "no renewal is sent for a session that is gone: {asked:?}"
    );
    assert_eq!(
        (gave, kept.as_deref()),
        (None, Some("new")),
        "the request is not sent again in the new session"
    );
    let (asked, gave, kept) = renewed(None, refused(), None);
    assert!(
        asked.is_empty(),
        "no renewal is sent after a sign-out: {asked:?}"
    );
    assert_eq!((gave, kept), (None, None));
}

#[test]
fn a_sign_in_while_the_renewal_is_on_its_way_is_kept() {
    let (_, gave, kept) = renewed(Some("old"), refused(), Some(Some("new")));
    assert_eq!(
        (gave, kept.as_deref()),
        (None, Some("new")),
        "the refused renewal ended the new session"
    );
    let (_, gave, kept) = renewed(Some("old"), token("fresh"), Some(Some("new")));
    assert_eq!(
        (gave, kept.as_deref()),
        (None, Some("new")),
        "the renewal replaced the new session"
    );
    let (_, gave, kept) = renewed(Some("old"), token("fresh"), Some(None));
    assert_eq!(
        (gave, kept),
        (None, None),
        "a renewal granted after a sign-out signed the page in again"
    );
}

// The closest test is `a_session_signed_in_after_the_request_is_kept_and_not_renewed`; it cannot be extended, because it holds no
// token replacements, and this checks the chain of replacements of one session the page remembers.
#[test]
fn a_request_is_sent_again_with_the_newest_token_of_its_own_session_within_the_remembered_replacements(
) {
    let sent_again_after = |replacements: usize| {
        let done = fake::run(|st| {
            st.save_session(Some(session("t0")));
            for n in 1..=replacements {
                keep_new_token(st, format!("t{n}"));
                // A token kept twice (the answer of a role delete is read in two places) is no replacement.
                keep_new_token(st, format!("t{n}"));
            }
            async move { renew(st, &session("t0")).await }
        });
        let asked = fake::asked();
        assert!(asked.is_empty(), "no renewal is sent: {asked:?}");
        done.and_then(gave)
    };
    assert_eq!(
        sent_again_after(1).as_deref(),
        Some("t1"),
        "a password change or a role delete ended the session"
    );
    assert_eq!(sent_again_after(REMEMBERED).as_deref(), Some("t32"));
    assert_eq!(
        sent_again_after(REMEMBERED + 1),
        None,
        "a request older than the remembered replacements was sent again"
    );
}

// The closest test is `the_session_that_expired_is_renewed_or_ended`; it cannot be extended, because it never reads which
// refusal ended the session, and this checks that only the refusal of the admin is remembered for the sign-in page.
#[test]
fn a_renewal_refused_for_the_admin_ends_the_session_and_says_why() {
    let forbidden = |detail: &str| (403, json!({"code": "PERMISSION_DENIED", "detail": detail}));
    let refused_with = |(status, body): (u16, Value)| {
        let done = fake::run(|st| {
            st.save_session(Some(session("old")));
            panel_refusal::landed("failed".into());
            fake::answer(status, body);
            async move {
                let gave = renew(st, &session("old")).await.ok().flatten();
                (
                    gave.is_none() && st.token().is_none(),
                    panel_refusal::WHY().as_deref() == Some("no_admin"),
                )
            }
        });
        let (ended, said) = done.unwrap_or_default();
        assert!(ended, "a refused renewal ends the session");
        said
    };
    assert!(refused_with(forbidden(
        "This account may not use the admin."
    )));
    assert!(!refused_with(forbidden(
        "Your role can't be used from this address."
    )));
    assert!(
        !refused_with(refused()),
        "a 401 ends the session without the sentence"
    );
}

// The closest test is `the_session_that_expired_is_renewed_or_ended`; it cannot be extended, because it renews once and drops the
// message, and this checks what the request that needed the token says and what the request after it sends (issue #1939).
#[test]
fn a_renewal_the_server_could_not_answer_keeps_the_session_for_the_next_request() {
    for (status, code, detail) in [
        (
            429,
            "TOO_MANY_ATTEMPTS",
            "Too many requests. Try again soon.",
        ),
        (500, "INTERNAL_ERROR", "Something failed on the server."),
        (503, "TEMPORARILY_UNAVAILABLE", "The server is busy."),
    ] {
        let done = fake::run(|st| {
            st.save_session(Some(session("old")));
            fake::answer(refused().0, refused().1);
            fake::answer(status, json!({"code": code, "detail": detail}));
            fake::answer(refused().0, refused().1);
            fake::answer(200, token("fresh").1);
            fake::answer(200, json!({"data": "read"}));
            async move {
                let first = call(st, "GET", "/first", None).await;
                let kept = st.token().map(|s| s.access_token);
                let next = call(st, "GET", "/next", None).await;
                (first, kept, next, st.token().map(|s| s.access_token))
            }
        });
        let (first, kept, next, now) = done.expect("both requests ended");
        assert_eq!(first, Err(detail.to_string()), "{status}");
        assert_eq!(kept.as_deref(), Some("old"), "a {status} ended the session");
        assert_eq!(next, Ok(json!({"data": "read"})), "{status}");
        assert_eq!(now.as_deref(), Some("fresh"));
        let sent: Vec<_> = fake::asked()
            .into_iter()
            .map(|a| (a.path, a.token))
            .collect();
        let with = |path: &str, token: Option<&str>| (path.to_string(), token.map(String::from));
        assert_eq!(
            sent,
            [
                with("/first", Some("old")),
                with("/auth/refresh", None),
                with("/next", Some("old")),
                with("/auth/refresh", None),
                with("/next", Some("fresh")),
            ],
            "{status}"
        );
    }
}
