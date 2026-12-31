//! The answer of a saved change of a user whose later read failed (#748): the caller's own session, renewed or ended, still
//! reaches them, with its cookie, and the answer says the change was saved.
//!
//! A new test file: the closest test is `a_failed_later_step_answers_its_problem_with_the_renewed_session_and_cookie` in
//! `auth/handlers/account_tests.rs`, which tests `reported` of the auth handlers. It cannot be extended: `changed_answer` is
//! private to the users handlers, and those tests reach only the items of `auth::handlers::account` through `super`.

use super::changed_answer;
use crate::ApiDoc;
use axum::response::IntoResponse;
use headla_core::ApiError as CoreError;
use headla_testkit::http::answer;
use headla_testkit::http::conform::{answer_schema, misfits};
use serde_json::{json, Value};
use utoipa::OpenApi;

const ID: &str = "018f0000-0000-7000-8000-000000000748";
const CLEARED: &str = "headla_refresh=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";

fn failed_read() -> Result<headla_services::UserWithRoles, CoreError> {
    Err(CoreError::internal("reading the user failed"))
}

/// Second review of #829: the answer `changed_answer` really builds fits the `ChangedUser` answer the document gives both
/// routes that send it, so a field added here that the document does not name fails the test.
fn assert_documented(body: &Value) {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    for path in ["/users/me", "/users/{id}"] {
        let schema = answer_schema(&doc, "PATCH", path, 200);
        assert!(schema.is_object(), "PATCH {path} describes its 200 answer");
        let wrong = misfits(&doc, schema, body, path);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

#[tokio::test]
async fn a_failed_read_after_the_save_still_answers_saved_with_the_ended_session_and_its_cookie() {
    let extra = vec![
        ("cache-control", "no-store".to_string()),
        ("set-cookie", CLEARED.to_string()),
    ];
    let reply = changed_answer(ID, failed_read(), Some((json!("ended"), extra)));
    let response = reply
        .map_err(|e| e.0)
        .expect("a saved change is not an error")
        .into_response();
    let cookies: Vec<_> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok().map(String::from))
        .collect();
    let (status, _, body) = answer(response).await;
    assert_eq!(status, 200, "{body}");
    assert_documented(&body);
    assert_eq!(body, json!({"data": {"id": ID, "session": "ended"}}));
    assert_eq!(cookies, [CLEARED], "the refresh cookie is removed");
}

#[tokio::test]
async fn a_failed_read_after_the_save_still_hands_over_the_renewed_tokens() {
    let tokens = json!({"access_token": "a-748", "expires": 900_000});
    let reply = changed_answer(ID, failed_read(), Some((tokens.clone(), vec![])));
    let response = reply
        .map_err(|e| e.0)
        .expect("a saved change is not an error")
        .into_response();
    let (status, _, body) = answer(response).await;
    assert_eq!(status, 200, "{body}");
    assert_documented(&body);
    assert_eq!(body, json!({"data": {"id": ID, "session": tokens}}));
}

#[test]
fn a_failed_read_of_a_change_that_left_the_session_alone_is_the_error() {
    let reply = changed_answer(ID, failed_read(), None);
    assert!(matches!(reply, Err(e) if matches!(e.0, CoreError::Internal(_))));
}
