//! Tests that come from RFC 9457 (Problem Details for HTTP APIs, July 2023): the media type
//! of section 3, the member types of section 3.1 and appendix A, the extension members of
//! section 3.2 and the two examples of section 3.

use super::*;
use crate::http::error::ApiError as Wrapped;
use axum::body::to_bytes;
use axum::http::header;
use axum::response::IntoResponse;
use headla_core::ApiError as Core;
use serde::Deserialize;

/// One of every kind of error the API can answer with.
fn every_error() -> Vec<Core> {
    vec![
        Core::Forbidden,
        Core::ForbiddenBecause("a column grant".into()),
        Core::InvalidPayload("p".into()),
        Core::InvalidQuery("q".into()),
        Core::InvalidCredentials,
        Core::InvalidToken,
        Core::TokenExpired,
        Core::NotFound("n".into()),
        Core::TooManyAttempts(61),
        Core::TooManyOpenRequests,
        Core::OtpRequired,
        Core::InvalidOtp,
        Core::TwoFactorSetupRequired,
        Core::SetupRequired,
        Core::SetupClosed,
        Core::FailedValidation("v".into()),
        Core::field("title", "can't be empty"),
        Core::NotUnique("u".into()),
        Core::Conflict("c".into()),
        Core::InvalidForeignKey("f".into()),
        Core::UnknownReference(headla_core::FieldError::new("author", "no such item")),
        Core::RouteNotFound("r".into()),
        Core::BodyTooSlow,
        Core::BodyTooLarge,
        Core::AddressTooLong,
        Core::Unavailable("a".into()),
        Core::Internal("inside story".into()),
    ]
}

/// The response of an error: (HTTP status, content type, body).
async fn answer(e: Core) -> (u16, String, serde_json::Value) {
    let response = Wrapped(e).into_response();
    let status = response.status().as_u16();
    let kind = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = to_bytes(response.into_body(), 1 << 16)
        .await
        .unwrap_or_default();
    (
        status,
        kind,
        serde_json::from_slice(&bytes).unwrap_or_default(),
    )
}

#[tokio::test]
async fn every_error_is_served_as_application_problem_json_with_the_same_status_in_the_body() {
    for e in every_error() {
        let name = e.code();
        let (status, kind, body) = answer(e).await;
        // Section 3: the media type; no parameters.
        assert_eq!(kind, "application/problem+json", "{name}");
        // Section 3.1.2: "Generators MUST use the same status code in the actual HTTP response".
        assert_eq!(body["status"].as_u64(), Some(u64::from(status)), "{name}");
        assert!(body.is_object(), "{name}: a problem is a JSON object");
    }
}

#[tokio::test]
async fn the_members_have_the_types_of_the_json_schema_in_appendix_a() {
    for e in every_error() {
        let name = e.code();
        let (_, _, v) = answer(e).await;
        // type: string, uri-reference (section 3.1.1).
        let kind = v["type"].as_str().unwrap_or("");
        assert!(kind.starts_with(TYPE_BASE), "{name}: {kind}");
        assert!(
            !kind.contains(' ') && kind != "about:blank",
            "{name}: {kind}"
        );
        // title: string; status: integer from 100 to 599; detail: string.
        assert!(v["title"].as_str().is_some_and(|t| !t.is_empty()), "{name}");
        assert!(
            v["status"]
                .as_u64()
                .is_some_and(|s| (100..=599).contains(&s)),
            "{name}"
        );
        assert!(
            v["detail"].as_str().is_some_and(|d| !d.is_empty()),
            "{name}"
        );
    }
}

#[test]
fn instance_is_a_uri_reference_with_the_full_path() {
    // Section 3.1.5; relative references can confuse, so the full path is used.
    for path in [
        "/items/articles",
        "/users/5ea8b9b4-c144-43bd-93a8-9c22c588c633/sessions",
    ] {
        let v = Problem::of(&Core::forbidden()).to_value(Some(path));
        let instance = v["instance"].as_str().unwrap_or("");
        assert_eq!(instance, path);
        assert!(instance.starts_with('/') && !instance.contains(' '));
    }
    assert!(Problem::of(&Core::forbidden())
        .to_value(None)
        .get("instance")
        .is_none());
}

#[test]
fn the_type_is_the_same_for_every_occurrence_and_different_for_each_kind() {
    // Section 3.1.1 ("primary identifier") and 3.1.3 (the title SHOULD NOT change).
    let mut seen = std::collections::BTreeMap::new();
    for e in every_error() {
        let a = Problem::of(&e).to_value(Some("/a"));
        let b = Problem::of(&e).to_value(Some("/b"));
        assert_eq!(
            (&a["type"], &a["title"]),
            (&b["type"], &b["title"]),
            "{}",
            e.code()
        );
        let kind = a["type"].as_str().unwrap_or("").to_string();
        if let Some(code) = seen.insert(kind.clone(), e.code()) {
            assert_eq!(code, e.code(), "{kind} is used by two kinds of problem");
        }
    }
}

/// A consumer that knows only the members of section 3.1 (extension members are ignored, as
/// section 3.2 asks).
#[derive(Deserialize)]
struct Consumer {
    r#type: String,
    title: String,
    status: u16,
    detail: String,
    instance: String,
}

#[test]
fn a_consumer_of_the_standard_members_can_read_our_problems() {
    let ours =
        Problem::of(&Core::not_unique("The slug is taken.")).to_value(Some("/items/articles"));
    let read: Result<Consumer, _> = serde_json::from_value(ours);
    let Ok(read) = read else {
        panic!("not readable")
    };
    assert_eq!(read.status, 409);
    assert_eq!(read.title, "Duplicate value");
    assert_eq!(read.detail, "The slug is taken.");
    assert_eq!(read.instance, "/items/articles");
    assert_eq!(read.r#type, "https://headla.com/problems/duplicate-value");
}

#[test]
fn the_out_of_credit_example_of_section_3_has_the_same_shape_as_ours() {
    // The example of RFC 9457 section 3: a 403 with type, title, detail, instance and
    // extension members. Ours has the same members plus `status`, `code` and `errors`.
    let rfc = serde_json::json!({
        "type": "https://example.com/probs/out-of-credit",
        "title": "You do not have enough credit.",
        "detail": "Your current balance is 30, but that costs 50.",
        "instance": "/account/12345/msgs/abc",
        "balance": 30,
        "accounts": ["/account/12345", "/account/67890"]
    });
    let ours = Problem::of(&Core::forbidden()).to_value(Some("/account/12345/msgs/abc"));
    for member in ["type", "title", "detail", "instance"] {
        assert!(
            rfc[member].is_string() && ours[member].is_string(),
            "{member}"
        );
    }
    assert_eq!(ours["status"], 403);
    assert!(
        ours["code"].is_string(),
        "an extension member that carries a stable machine code"
    );
}

#[test]
fn the_validation_example_of_section_3_has_an_errors_array_of_objects() {
    // The second example of section 3 carries an "errors" extension: an array of objects, each
    // pointing at what is wrong. Ours lists {field, message}.
    let v =
        Problem::of(&Core::field("age", "must be a positive integer")).to_value(Some("/details"));
    assert_eq!(v["status"], 400);
    let list = v["errors"].as_array().cloned().unwrap_or_default();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["field"], "age");
    assert_eq!(list[0]["message"], "must be a positive integer");
    // Problems that are not about fields have an empty list, never a missing one.
    assert_eq!(
        Problem::of(&Core::forbidden()).to_value(None)["errors"],
        serde_json::json!([])
    );
}

#[tokio::test]
async fn a_server_error_says_nothing_about_the_inside() {
    // Section 5 (Security Considerations): do not leak implementation details.
    let (status, _, v) = answer(Core::Internal("password=hunter2 at 10.0.0.9".into())).await;
    assert_eq!(status, 500);
    let text = v.to_string();
    for secret in ["hunter2", "10.0.0.9", "password="] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
}
