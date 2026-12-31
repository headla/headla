//! The answers of the system routes fit the shapes the OpenAPI document names for them (issue #718): each answer the server
//! really sends is checked once against the described schema, so a shape and its description cannot drift apart.
//!
//! The closest test is `a_schema_writers_no_op_change_answers_no_hidden_field` in `model_answers.rs`, which builds the same router
//! over a seeded environment; it cannot be extended, because it checks what one writer of the model sees, while this test reads
//! some forty routes of every system domain as the administrator and compares each answer with the document.

mod common;
#[path = "system_answers/writes.rs"]
mod writes;

use headla_testkit::http::conform::{answer_schema, misfits};
use headla_testkit::provider_server::FakeProvider;
use headla_wire::auth::{AccessToken, Enrolled};

use headla_api::ApiDoc;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use utoipa::OpenApi;

/// One request to check: method, the path as the document names it, the path sent, and the JSON body (null for none).
type Call = (&'static str, &'static str, String, Value);

/// (status, body) of `method uri` with `body`, sent with `token`.
async fn call(
    app: &axum::Router,
    token: &str,
    (method, uri, body): (&str, &str, &Value),
) -> (u16, Value) {
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    common::send(app, method, uri, Some(token), &text).await
}

/// The routes read as the administrator that name nothing in their path.
const FIXED: [&str; 28] = [
    "/",
    "/server/info",
    "/server/health",
    "/server/security-events",
    "/setup",
    "/settings",
    "/auth/methods",
    "/auth/identities",
    "/auth/providers",
    "/auth/sessions",
    "/auth/2fa",
    "/users/me",
    "/users/me/preferences",
    "/users/me/abilities",
    "/users",
    "/roles",
    "/access-policies",
    "/permissions",
    "/policies",
    "/tokens",
    "/webhooks",
    "/jobs",
    "/jobs/stats",
    "/activity",
    "/collections",
    "/fields",
    "/relations",
    "/model/export",
];

/// The routes read as the administrator, with the ids of what `writes::made` made.
fn reads(ids: &Value, me: &str) -> Vec<Call> {
    let [role, hook, policy] =
        ["roles", "webhooks", "access-policies"].map(|k| ids[k].as_str().unwrap_or(""));
    let mut out: Vec<Call> = FIXED
        .iter()
        .map(|p| ("GET", *p, p.to_string(), Value::Null))
        .collect();
    let named = [
        ("/users/{id}", format!("/users/{me}")),
        ("/users/{id}/sessions", format!("/users/{me}/sessions")),
        ("/roles/{id}", format!("/roles/{role}")),
        (
            "/access-policies/{id}",
            format!("/access-policies/{policy}"),
        ),
        ("/webhooks/{id}", format!("/webhooks/{hook}")),
        (
            "/webhooks/{id}/deliveries",
            format!("/webhooks/{hook}/deliveries"),
        ),
        ("/collections/{collection}", "/collections/articles".into()),
        ("/fields/{collection}", "/fields/articles".into()),
        (
            "/fields/{collection}/{field}",
            "/fields/articles/title".into(),
        ),
        ("/indexes/{collection}", "/indexes/articles".into()),
    ];
    out.extend(
        named
            .into_iter()
            .map(|(path, uri)| ("GET", path, uri, Value::Null)),
    );
    out.push((
        "PATCH",
        "/users/{id}",
        format!("/users/{me}"),
        json!({"first_name": "Ada"}),
    ));
    out
}

/// The answer of one call, which must succeed, and its misfits against what `doc` describes for it.
pub async fn fitted(
    app: &axum::Router,
    token: &str,
    doc: &Value,
    c: &Call,
) -> (Value, Vec<String>) {
    let (method, path, uri, body) = c;
    let (st, v) = call(app, token, (method, uri, body)).await;
    assert!(st < 300, "{method} {uri}: {st} {v}");
    let schema = answer_schema(doc, method, path, st);
    assert!(
        schema.is_object(),
        "{method} {path} describes no {st} answer"
    );
    let wrong = misfits(doc, schema, &v, &format!("{method} {uri}"));
    (v, wrong)
}

/// The misfits of each answer of `calls` against what `doc` describes for it; every call must succeed.
async fn checked(app: &axum::Router, token: &str, doc: &Value, calls: Vec<Call>) -> Vec<String> {
    let mut wrong = vec![];
    for c in &calls {
        wrong.extend(fitted(app, token, doc, c).await.1);
    }
    wrong
}

/// The answers no built-in method sends (an enrolment, a callback that answers with a token), checked as they serialise.
fn built(doc: &Value) -> Vec<String> {
    let enrolled = serde_json::to_value(Enrolled { enrolled: true }).unwrap_or_default();
    let token = AccessToken {
        access_token: "a".into(),
        expires: 900,
        refresh_token: Some("r".into()),
    };
    let token = serde_json::to_value(token).unwrap_or_default();
    let answers = [
        ("POST", "/auth/{method}/enrol", enrolled),
        ("GET", "/auth/{method}/callback", token.clone()),
        ("POST", "/auth/{method}/callback", token),
    ];
    answers
        .into_iter()
        .flat_map(|(method, path, data)| {
            let schema = answer_schema(doc, method, path, 200);
            misfits(doc, schema, &json!({"data": data}), path)
        })
        .collect()
}

#[tokio::test]
async fn the_system_answers_fit_the_shapes_the_document_names() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
        let idp = FakeProvider::start().await.unwrap();
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let (_, me) = call(&app, &admin, ("GET", "/users/me", &Value::Null)).await;
        let (ids, mut wrong) = writes::made(&app, &admin, &doc, &idp).await;
        let id = me["data"]["id"].as_str().unwrap_or_default().to_string();
        let calls = writes::writes(&ids).into_iter().chain(reads(&ids, &id));
        wrong.extend(checked(&app, &admin, &doc, calls.collect()).await);
        wrong.extend(built(&doc));
        let last = writes::own_roles(&me["data"], &ids["roles"]);
        let (changed, own) = fitted(&app, &admin, &doc, &last).await;
        assert!(changed["data"]["session"].is_object(), "{changed}");
        wrong.extend(own);
        assert_eq!(wrong, Vec::<String>::new());
    })
    .await;
}

// The answers of a saved change whose session renewal failed (#748) cannot be brought about through the router, so the
// test above cannot reach them. The closest test is `the_system_answers_fit_the_shapes_the_document_names`; this one checks
// the answers `renewed` builds for that case against the same document, and that another value of `session` is refused.
#[test]
fn an_ended_session_fits_the_answers_of_the_routes_that_renew_it() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let ended = json!({"data": {"session": "ended"}});
    let user = json!({"data": {"id": "1", "email": "a@example.com", "first_name": "A", "last_name": "B",
        "roles": [], "status": "active", "last_access": null, "session": "ended"}});
    let saved = json!({"data": {"id": "1", "session": "ended"}});
    let schema = answer_schema(&doc, "PATCH", "/users/{id}", 200);
    // Since issue #1142 an id alone is an answer, to a caller who may read nothing else of the person; a session alone is none.
    let nobody = json!({"data": {"session": "ended"}});
    assert!(
        !misfits(&doc, schema, &nobody, "nobody").is_empty(),
        "an answer without an id is no answer"
    );
    for (method, path, body) in [
        ("POST", "/auth/password/change", &ended),
        ("DELETE", "/roles/{id}", &ended),
        ("PATCH", "/users/me", &user),
        ("PATCH", "/users/{id}", &user),
        // Review of #718 (#829): the change is saved and reading the user again failed, so only the id comes with the session.
        ("PATCH", "/users/me", &saved),
        ("PATCH", "/users/{id}", &saved),
    ] {
        let schema = answer_schema(&doc, method, path, 200);
        assert_eq!(
            misfits(&doc, schema, body, path),
            Vec::<String>::new(),
            "{method} {path}"
        );
        let mut other = body.clone();
        other["data"]["session"] = json!("closed");
        assert!(
            !misfits(&doc, schema, &other, path).is_empty(),
            "{method} {path} takes any session"
        );
    }
}
