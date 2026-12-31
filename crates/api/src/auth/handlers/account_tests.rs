//! The caller's session in the answer of a saved change (issue #748): `session_after` for a renewed and an ended session, with
//! and without the refresh cookie, and `reported` for a saved change whose later step failed.
//!
//! A new test file: the closest tests are those of `refresh_tests.rs` (`a_cookie_client_never_gets_the_refresh_token_in_the_answer`),
//! which test the answer of a sign-in alone. They cannot be extended: `session_after` and `reported` take an `AppState`
//! (the cookie's name comes from the project's address), and the merge gate's mutation run counts only this crate's tests.

use super::{append_headers, reported, session_after};
use crate::auth::handlers::support::{admin_token, state_over};
use crate::http::state::AppState;
use axum::http::{HeaderMap, HeaderValue};
use headla_core::{ApiError as CoreError, Caller, ACCESS_TOKEN_TTL_MS, AUTHENTICATED_ROLE};
use headla_services::{Changed, RolePatch, Rotation, SessionAfterSave};
use headla_testkit::{http::answer, with_env};

const NEW_ACCESS: &str = "new-access-token-748";
const NEW_REFRESH: &str = "new-refresh-token-748";
/// The refresh cookie of a project served over plain HTTP, as a browser sends it back.
const SENT_COOKIE: &str = "headla_refresh=old-refresh-token-748";
/// The `Set-Cookie` that removes that cookie.
const CLEARED: &str = "headla_refresh=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";

fn renewed() -> SessionAfterSave {
    SessionAfterSave::Renewed(Changed {
        access_token: NEW_ACCESS.into(),
        expires: ACCESS_TOKEN_TTL_MS,
        refresh: Rotation {
            refresh_token: NEW_REFRESH.into(),
            refresh_secs: 86_400,
            persistent: true,
        },
    })
}

/// Ann, in a session, with no role of her own: she may use the admin while the signed-in role may (issue #1119).
fn ann() -> Caller {
    Caller {
        user: Some("ann".into()),
        session: Some("s-1119".into()),
        ..Caller::anon()
    }
}

fn with_cookie() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("cookie", HeaderValue::from_static(SENT_COOKIE));
    h
}

/// `body(state)` with the API state over a test environment's services.
async fn with_state<F, Fut>(body: F)
where
    F: FnOnce(AppState) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    with_env(false, |env| async move {
        body(state_over(env.offline_services())).await;
    })
    .await;
}

fn header<'a>(extra: &'a [(&'static str, String)], name: &str) -> Vec<&'a str> {
    extra
        .iter()
        .filter(|(n, _)| *n == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

#[tokio::test]
async fn a_renewed_session_sends_the_new_refresh_token_as_the_cookie_it_came_with() {
    with_state(|s| async move {
        let (value, extra) = session_after(&s, (&ann(), &with_cookie()), renewed()).await;
        assert_eq!(value["access_token"], NEW_ACCESS, "{value}");
        assert_eq!(value["expires"], ACCESS_TOKEN_TTL_MS, "{value}");
        assert!(
            value.get("refresh_token").is_none(),
            "not in the answer: {value}"
        );
        assert_eq!(header(&extra, "cache-control"), ["no-store"]);
        let cookie = header(&extra, "set-cookie");
        assert_eq!(cookie.len(), 1, "{extra:?}");
        assert!(
            cookie[0].starts_with(&format!("headla_refresh={NEW_REFRESH};")),
            "{cookie:?}"
        );
        assert!(
            cookie[0].contains("HttpOnly") && cookie[0].contains("Max-Age=86400"),
            "{cookie:?}"
        );
        assert_eq!(extra.len(), 2, "{extra:?}");
    })
    .await;
}

#[tokio::test]
async fn a_renewed_session_without_the_cookie_gets_the_new_refresh_token_in_the_value() {
    with_state(|s| async move {
        let (value, extra) = session_after(&s, (&ann(), &HeaderMap::new()), renewed()).await;
        assert_eq!(value["access_token"], NEW_ACCESS, "{value}");
        assert_eq!(value["refresh_token"], NEW_REFRESH, "{value}");
        assert_eq!(header(&extra, "cache-control"), ["no-store"]);
        assert!(header(&extra, "set-cookie").is_empty(), "{extra:?}");
        assert_eq!(extra.len(), 1, "{extra:?}");
    })
    .await;
}

/// `session_after` of an ended session for a request with `headers`: says "ended", never caches, and sends `cookie` (if any).
async fn assert_ended(s: &AppState, headers: &HeaderMap, cookie: Option<&str>) {
    let (value, extra) = session_after(s, (&ann(), headers), SessionAfterSave::Ended).await;
    assert_eq!(value, serde_json::json!("ended"));
    assert_eq!(header(&extra, "cache-control"), ["no-store"]);
    assert_eq!(
        header(&extra, "set-cookie"),
        cookie.into_iter().collect::<Vec<_>>()
    );
    assert_eq!(extra.len(), 1 + usize::from(cookie.is_some()), "{extra:?}");
}

#[tokio::test]
async fn an_ended_session_says_ended_and_removes_only_a_cookie_that_was_sent() {
    with_state(|s| async move {
        assert_ended(&s, &with_cookie(), Some(CLEARED)).await;
        assert_ended(&s, &HeaderMap::new(), None).await;
    })
    .await;
}

/// Issue #1251. Closest test: `a_renewed_session_sends_the_new_refresh_token_as_the_cookie_it_came_with` above, whose person has no
/// session in the database; whether the session ended needs one, and reads that fail.
#[tokio::test]
async fn a_read_that_fails_once_keeps_the_browser_session_and_one_that_fails_on_ends_it() {
    with_env(true, |env| async move {
        let (services, reads) = env.services_with_failing_reads();
        let s = state_over(services);
        let access = admin_token(&s).await;
        let me = || s.services.auth.authenticate(Some(&access), None);
        let acc = me().await.expect("signed in");
        reads.fail(0, 1);
        let (value, extra) = session_after(&s, (&acc, &with_cookie()), renewed()).await;
        assert_eq!(value["access_token"], NEW_ACCESS, "{value}");
        let cookie = header(&extra, "set-cookie");
        assert!(cookie[0].contains(NEW_REFRESH), "{cookie:?}");
        assert!(me().await.is_ok(), "the session stays");
        // A refusal is an answer: it is not asked a second time (that read would fail).
        let off = RolePatch {
            admin_access: Some(false),
            ..Default::default()
        };
        let roles = &s.services.roles;
        let saved = roles.update(AUTHENTICATED_ROLE, &off, &acc).await;
        assert_eq!(saved, Ok(()));
        reads.fail(1, 1);
        let refused = session_after(&s, (&ann(), &with_cookie()), renewed()).await;
        assert_eq!((refused.0, reads.left()), (serde_json::json!("ended"), 1));
        reads.fail(0, 2);
        let (value, extra) = session_after(&s, (&acc, &with_cookie()), renewed()).await;
        assert_eq!(value, serde_json::json!("ended"));
        assert_eq!(header(&extra, "set-cookie"), [CLEARED]);
        assert_eq!(reads.left(), 0);
        let after = me().await;
        assert!(matches!(after, Err(CoreError::InvalidToken)), "{after:?}");
    })
    .await;
}

#[tokio::test]
async fn a_failed_later_step_answers_its_problem_with_the_renewed_session_and_cookie() {
    with_state(|s| async move {
        let failed = CoreError::internal("rebuilding the policies failed");
        let response = reported(&s, (&ann(), &with_cookie()), Some(renewed()), failed).await;
        let cookies: Vec<String> = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_string))
            .collect();
        let no_store = response.headers().get("cache-control").cloned();
        let (status, kind, body) = answer(response).await;
        assert_eq!(status, 500, "{body}");
        assert_eq!(kind, crate::http::problem::CONTENT_TYPE);
        assert_eq!(body["code"], "INTERNAL_ERROR", "{body}");
        assert_eq!(body["session"]["access_token"], NEW_ACCESS, "{body}");
        assert_eq!(body["saved"], true, "the change is saved (#786): {body}");
        assert_eq!(cookies.len(), 1, "{cookies:?}");
        assert!(
            cookies[0].starts_with(&format!("headla_refresh={NEW_REFRESH};")),
            "{cookies:?}"
        );
        assert_eq!(
            no_store.as_ref().and_then(|v| v.to_str().ok()),
            Some("no-store")
        );
    })
    .await;
}

// Issue #786. The closest test is `a_failed_later_step_answers_its_problem_with_the_renewed_session_and_cookie` above; it cannot be
// extended, because it renews the caller's session: here the change did not touch it, so no session and no cookie are sent.
#[tokio::test]
async fn a_failed_later_step_of_a_change_that_left_the_session_says_saved_and_sends_no_session() {
    with_state(|s| async move {
        let failed = CoreError::internal("rebuilding the policies failed");
        let response = reported(&s, (&ann(), &with_cookie()), None, failed).await;
        assert!(response.headers().get("set-cookie").is_none());
        let (status, _, body) = answer(response).await;
        assert_eq!(status, 500, "{body}");
        assert_eq!(body["saved"], true, "{body}");
        assert!(body.get("session").is_none(), "{body}");
    })
    .await;
}

// Issue #786. The closest test is `a_failed_later_step_answers_its_problem_with_the_renewed_session_and_cookie` above, which sends
// only valid header names; it cannot give a bad one, so this checks that a bad name is skipped instead of a panic.
#[test]
fn a_header_with_a_bad_name_is_skipped_and_never_a_panic() {
    use axum::response::IntoResponse;
    let mut response = axum::http::StatusCode::OK.into_response();
    let extra = vec![
        ("Not A Name", "x".to_string()),
        ("cache-control", "no-store".to_string()),
    ];
    append_headers(&mut response, extra);
    assert_eq!(response.headers().len(), 1, "{:?}", response.headers());
    assert_eq!(response.headers()["cache-control"], "no-store");
}
