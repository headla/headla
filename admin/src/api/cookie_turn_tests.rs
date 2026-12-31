//! Tests of the turn that requests take which set or clear the refresh cookie (issue #1230): which requests take one, and that a changed
//! password and a renewal never run together, whichever was sent first.

// The closest test is `a_request_that_sets_the_cookie_is_sent_only_after_the_renewal_on_its_way_was_answered`
// (`renewal_together_tests.rs`); it cannot be extended, because its requests carry no session, and these are changes of a signed-in
// person, which carry the access token of the session and get a new one.

use super::tests::{gave, session, token};
use super::together_tests::{together, Together};
use super::*;
use crate::api::client::call_refused;
use crate::api::cookie_turn::waits_for_renewal;
use crate::api::fake;
use futures_util::FutureExt;
use serde_json::json;
use std::future::Future;
use std::pin::Pin;

const CHANGE: &str = "/auth/password/change";

#[test]
fn every_request_whose_answer_sets_or_clears_the_cookie_waits() {
    for (method, path) in [
        ("POST", "/auth/login"),
        ("POST", "/auth/logout"),
        ("POST", "/auth/refresh"),
        ("POST", "/auth/pending"),
        ("POST", "/auth/password/change"),
        ("POST", "/auth/2fa/enable"),
        ("POST", "/auth/2fa/disable"),
        ("POST", "/auth/2fa/codes"),
        ("PATCH", "/users/me"),
        ("DELETE", "/roles/r1"),
    ] {
        assert!(waits_for_renewal(method, path), "{method} {path}");
    }
    for (method, path) in [
        ("GET", "/auth/methods"),
        ("POST", "/auth/password/forgot"),
        ("PATCH", "/users/me/preferences"),
        ("GET", "/items/articles"),
    ] {
        assert!(!waits_for_renewal(method, path), "{method} {path}");
    }
}

/// Start `request` and leave it waiting for its held answer, so that another request may be answered first.
fn started<F: Future>(request: F) -> Pin<Box<F>> {
    let mut request = Box::pin(request);
    assert!((&mut request).now_or_never().is_none(), "it did not wait");
    request
}

#[test]
fn a_renewal_waits_for_a_password_change_and_then_asks_for_nothing() {
    // The change replaces the refresh token: a renewal sent beside it carries the replaced one, is refused and clears the new cookie.
    let (status, body) = token("changed");
    fake::answer_held(status, body.clone());
    let old = session("old");
    let Together {
        before,
        after,
        done,
        kept,
        ..
    } = together(
        |st| call_refused(st, "POST", CHANGE, Some(json!({}))),
        |st| renew(st, &old),
        |_| {},
    );
    assert_eq!(before, [CHANGE], "the renewal did not wait");
    assert!(after.is_empty(), "the session is new already: {after:?}");
    let (_, renewal) = done.expect("both ended");
    assert_eq!(gave(renewal).as_deref(), Some("changed"));
    assert_eq!(kept.as_deref(), Some("changed"));

    // The same when the renewal goes on before the page that asked for the change reads its answer: the new token is kept inside the
    // turn of the change (issue #1298).
    fake::answer_held(status, body);
    let first = together(
        |st| renew(st, &old),
        |st| started(call_refused(st, "POST", CHANGE, Some(json!({})))),
        |_| {},
    );
    assert_eq!(first.before, [CHANGE], "the renewal did not wait");
    assert!(first.after.is_empty(), "asked again: {:?}", first.after);
    let (renewal, change) = first.done.expect("both ended");
    assert_eq!(gave(renewal).as_deref(), Some("changed"));
    assert!(change.is_ok());
    assert_eq!(first.kept.as_deref(), Some("changed"));
}

// The closest test is `a_password_change_waits_for_a_renewal_and_is_sent_in_its_own_session_only` below; it cannot be extended, because
// it runs a change after a renewal, and these are two changes, of which the first gives the token (issue #1298).
#[test]
fn a_change_in_line_is_sent_with_the_token_the_change_before_it_gave() {
    fake::answer_held(200, token("first").1);
    fake::answer(200, token("second").1);
    let ran = together(
        |st| call_refused(st, "DELETE", "/roles/r1", None),
        |st| started(call_refused(st, "POST", CHANGE, Some(json!({})))),
        |_| {},
    );
    assert_eq!(ran.before, [CHANGE]);
    assert_eq!(ran.after, ["/roles/r1"], "sent once");
    assert_eq!(ran.tokens, [Some("first".to_string())]);
    assert!(ran
        .done
        .is_some_and(|(delete, change)| delete.is_ok() && change.is_ok()));
    assert_eq!(
        ran.kept.as_deref(),
        Some("second"),
        "the older token of the change read last replaced the newer one"
    );
}

// The closest test is `a_password_change_waits_for_a_renewal_and_is_sent_in_its_own_session_only` below; it cannot be extended, because
// its change is never sent, and this one is answered after its session ended on the page (issue #1298).
#[test]
fn the_token_of_a_change_answered_after_its_session_ended_is_not_kept() {
    for now in [None, Some("new")] {
        fake::answer_held(200, token("changed").1);
        let ran = together(
            |st| call_refused(st, "POST", CHANGE, Some(json!({}))),
            |_| std::future::ready(()),
            move |st| st.save_session(now.map(session)),
        );
        assert!(ran.done.is_some_and(|(change, ())| change.is_ok()));
        assert_eq!(ran.kept.as_deref(), now, "another session took its place");
    }
}

#[test]
fn a_password_change_waits_for_a_renewal_and_is_sent_in_its_own_session_only() {
    let old = session("old");
    let changed_while = |meanwhile: fn(AppState)| {
        fake::answer_held(200, token("fresh").1);
        together(
            |st| renew(st, &old),
            |st| call_refused(st, "POST", CHANGE, Some(json!({}))),
            meanwhile,
        )
    };
    let signed_out = changed_while(|st| st.save_session(Some(session("new"))));
    assert_eq!(signed_out.before, ["/auth/refresh"]);
    assert!(
        signed_out.after.is_empty(),
        "sent in the session of another sign-in: {:?}",
        signed_out.after
    );
    let (_, change) = signed_out.done.expect("both ended");
    assert_eq!(
        change.map_err(|r| r.message),
        Err("Your session ended. Please sign in again.".to_string())
    );
    assert_eq!(signed_out.kept.as_deref(), Some("new"));

    let waited = changed_while(|_| fake::answer(200, token("changed").1));
    assert_eq!(waited.before, ["/auth/refresh"], "the change did not wait");
    assert_eq!(waited.after, [CHANGE]);
    assert_eq!(
        waited.tokens,
        [Some("fresh".to_string())],
        "sent with the token the renewal gave"
    );
    assert!(waited.done.is_some_and(|(_, change)| change.is_ok()));
    assert_eq!(waited.kept.as_deref(), Some("changed"));
}
