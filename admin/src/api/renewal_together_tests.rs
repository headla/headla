//! Tests of requests that run together with a renewal (issue #550): the requests that wait for it, a sign-in and a sign-out sent
//! while it is on its way, and a renewal whose caller is gone before its answer arrives.

// The closest test is `a_sign_in_while_the_renewal_is_on_its_way_is_kept` (`renewal_tests.rs`); it cannot be extended, because it
// runs one renewal alone, and these run it together with other requests whose answers arrive in a set order.

use super::tests::{gave, refused, session, token};
use super::*;
use crate::api::client::{call_refused, raw};
use crate::api::fake;
use futures_util::future::join;
use futures_util::FutureExt;
use serde_json::{json, Value};
use std::future::Future;

/// What two requests run [`together`] did.
pub(super) struct Together<A, B> {
    /// The paths asked before the held answers arrived.
    pub(super) before: Vec<String>,
    /// The paths asked after, and the access token each was sent with.
    pub(super) after: Vec<String>,
    pub(super) tokens: Vec<Option<String>>,
    /// What both gave, when both ended after the held answers arrived.
    pub(super) done: Option<(A, B)>,
    /// The session the page keeps.
    pub(super) kept: Option<String>,
}

/// Run `first` and `second` together in a page holding the session "old": both are polled until they wait for a held answer, then
/// `meanwhile` runs (what the page does before that answer arrives) and the held answers arrive.
pub(super) fn together<A: Future, B: Future>(
    first: impl FnOnce(AppState) -> A,
    second: impl FnOnce(AppState) -> B,
    meanwhile: impl FnOnce(AppState),
) -> Together<A::Output, B::Output> {
    let sent = || -> (Vec<String>, Vec<Option<String>>) {
        fake::asked().into_iter().map(|a| (a.path, a.token)).unzip()
    };
    AppState::in_test_scope(|st| {
        fake::asked();
        // A fresh page: no replacement of an "old" from an earlier run.
        REPLACED.with(|r| r.borrow_mut().clear());
        st.save_session(Some(session("old")));
        let mut both = Box::pin(join(first(st), second(st)));
        let soon = (&mut both).now_or_never();
        let (before, _) = sent();
        meanwhile(st);
        fake::release();
        let done = match soon {
            Some(_) => None,
            None => (&mut both).now_or_never(),
        };
        let (after, tokens) = sent();
        Together {
            before,
            after,
            tokens,
            done,
            kept: st.token().map(|s| s.access_token),
        }
    })
}

/// Run a request to /late, whose answer is held, [`together`] with `second`: (what /late gave, what `second` gave, the paths asked
/// after the held answer arrived, the session the page keeps).
fn late_with<B: Future>(
    second: impl FnOnce(AppState) -> B,
) -> (Option<Value>, B::Output, Vec<String>, Option<String>) {
    let Together {
        after, done, kept, ..
    } = together(|st| call_refused(st, "GET", "/late", None), second, |_| {});
    let (late, second) = done.expect("both requests were answered");
    (late.ok(), second, after, kept)
}

#[test]
fn a_request_answered_after_the_renewal_is_sent_again_with_the_renewed_token() {
    // The request to /late is sent first with "old", and its 401 arrives only after the request to /soon renewed "old".
    fake::answer_held(401, refused().1);
    fake::answer(401, refused().1);
    let (status, body) = token("fresh");
    fake::answer(status, body);
    fake::answer(200, json!({"data": "soon"}));
    fake::answer(200, json!({"data": "late"}));
    let (late, soon, after, kept) = late_with(|st| call_refused(st, "GET", "/soon", None));
    assert_eq!(soon.ok(), Some(json!({"data": "soon"})));
    assert_eq!(
        late,
        Some(json!({"data": "late"})),
        "the late 401 ended a session that is fine"
    );
    assert_eq!(
        after,
        ["/late"],
        "sent again with the renewed token, no second renewal"
    );
    assert_eq!(kept.as_deref(), Some("fresh"));
}

#[test]
fn a_request_waiting_for_the_renewal_gets_its_token_but_never_a_new_sign_in() {
    let (status, body) = token("fresh");
    fake::answer_held(status, body.clone());
    let old = session("old");
    let Together {
        before, done, kept, ..
    } = together(|st| renew(st, &old), |st| renew(st, &old), |_| {});
    let (first, second) = done.expect("both renewals ended");
    assert_eq!(before, ["/auth/refresh"], "one renewal at a time");
    assert_eq!(
        (gave(first), gave(second)),
        (Some("fresh".into()), Some("fresh".into()))
    );
    assert_eq!(kept.as_deref(), Some("fresh"));

    fake::answer_held(status, body);
    let Together { done, kept, .. } = together(
        |st| renew(st, &old),
        |st| renew(st, &old),
        |st| st.save_session(Some(session("new"))),
    );
    let (first, second) = done.expect("both renewals ended");
    assert_eq!(
        (gave(first), gave(second)),
        (None, None),
        "a request of the old session was given the new sign-in's token"
    );
    assert_eq!(kept.as_deref(), Some("new"));

    // An answer gave the same session a newer token while the renewal was on its way: the session goes on with it, whatever the
    // renewal is answered (issue #1230).
    for (status, body) in [token("fresh"), refused()] {
        fake::answer_held(status, body);
        let Together { done, kept, .. } = together(
            |st| renew(st, &old),
            |st| renew(st, &old),
            |st| keep_new_token(st, "changed".into()),
        );
        let (first, second) = done.expect("both renewals ended");
        assert_eq!(
            (gave(first), gave(second)),
            (Some("changed".into()), Some("changed".into())),
            "the overtaken renewal ({status}) ended the session"
        );
        assert_eq!(kept.as_deref(), Some("changed"));
    }
}

#[test]
fn a_request_that_sets_the_cookie_is_sent_only_after_the_renewal_on_its_way_was_answered() {
    // The refused renewal clears the refresh cookie when its answer arrives: a sign-in answered before it would lose its cookie. A
    // second refresh sent beside it would be refused, because the server takes each refresh token once (issue #1230).
    for path in ["/auth/login", "/auth/refresh", "/auth/pending"] {
        fake::answer_held(refused().0, refused().1);
        let (status, body) = token("new");
        fake::answer(status, body);
        let old = session("old");
        let Together {
            before,
            after,
            done,
            kept,
            ..
        } = together(
            |st| renew(st, &old),
            |st| async move {
                st.save_session(None);
                raw("POST", path, Some(json!({}))).await
            },
            |_| {},
        );
        assert_eq!(before, ["/auth/refresh"], "{path} did not wait");
        assert_eq!(after, [path]);
        let (renewal, sign_in) = done.expect("both ended");
        assert_eq!(gave(renewal), None);
        assert_eq!(sign_in.map(|(status, _)| status), Ok(200));
        assert_eq!(
            kept, None,
            "the refused renewal of the signed-out session changed nothing"
        );
    }
}

#[test]
fn a_request_answered_after_a_role_delete_gave_its_session_a_new_token_is_sent_again_with_it() {
    // The request to /late is sent first with "old"; the delete of an own role answers with the session's new token before the
    // 401 of /late arrives.
    fake::answer_held(refused().0, refused().1);
    fake::answer(200, token("changed").1);
    fake::answer(200, json!({"data": "late"}));
    let (late, _, after, kept) = late_with(|st| call_refused(st, "DELETE", "/roles/r-1", None));
    assert_eq!(
        late,
        Some(json!({"data": "late"})),
        "a request of the session ended after the session was given a new token"
    );
    assert_eq!(
        after,
        ["/late"],
        "sent again with the new token, no renewal"
    );
    assert_eq!(kept.as_deref(), Some("changed"));
}

#[test]
fn a_renewal_stays_under_way_until_its_answer_arrives_when_its_caller_is_gone() {
    // A sign-out unmounts the page that started the renewal and drops its task; the refresh request is still on its way, and its
    // refusal clears the refresh cookie when it arrives, so the next sign-in must wait for it.
    fake::answer_held(refused().0, refused().1);
    fake::answer(200, token("new").1);
    AppState::in_test_scope(|st| {
        fake::asked();
        st.save_session(Some(session("old")));
        let old = session("old");
        let mut renewing = Box::pin(renew(st, &old));
        assert!((&mut renewing).now_or_never().is_none());
        drop(renewing);
        st.save_session(None);
        let mut sign_in = Box::pin(raw("POST", "/auth/login", Some(json!({}))));
        assert!(
            (&mut sign_in).now_or_never().is_none(),
            "the sign-in did not wait"
        );
        let paths = || {
            fake::asked()
                .into_iter()
                .map(|a| a.path)
                .collect::<Vec<_>>()
        };
        assert_eq!(paths(), ["/auth/refresh"]);
        fake::release();
        let signed_in = (&mut sign_in).now_or_never();
        assert_eq!(
            signed_in.map(|r| r.map(|(status, _)| status)),
            Some(Ok(200))
        );
        assert_eq!(paths(), ["/auth/login"]);
        assert_eq!(
            st.token(),
            None,
            "the refused renewal of the signed-out session changed nothing"
        );
    });
}

#[test]
fn a_sign_out_is_sent_only_after_the_renewal_on_its_way_was_answered() {
    // A granted renewal sets a new refresh cookie: a sign-out sent before it arrived revokes only the replaced one, and a reload
    // would sign the person in again.
    fake::answer_held(200, token("fresh").1);
    fake::answer(204, Value::Null);
    let old = session("old");
    let Together {
        before,
        after,
        done,
        kept,
        ..
    } = together(|st| renew(st, &old), |st| st.sign_out(), |_| {});
    assert_eq!(
        before,
        ["/auth/refresh"],
        "the sign-out did not wait for the renewal"
    );
    assert_eq!(after, ["/auth/logout"]);
    assert!(done.is_some(), "both ended");
    assert_eq!(kept, None, "the page stayed signed in");
}
