//! What the address of the server and `/server/info` answer, and to whom (issue #1374; OWASP ASVS 5.0.0 V13.4: no version or component
//! details for people who are not signed in).
//!
//! Closest existing tests: `the_system_answers_fit_the_shapes_the_document_names` (`system_answers.rs`), which reads both as the
//! administrator, and `an_empty_project_refuses_everything_but_the_setup_and_the_ping` (`server/tests/setup.rs`), whose requests carry
//! no `Accept`. Neither asks the same address as a browser and as a program, nor as several people. A grant with a column list and a
//! sign-in whose two-factor setup is not done are in `server/tests/grant_columns.rs` and `two_factor_roles.rs`.

mod common;

use axum::http::HeaderValue;
use axum::Router;
use common::{as_admin, exchange, send, sign_in, Answer};
use headla_core::ApiError;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// What a browser sends when a person types an address.
const BROWSER: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// The answer to `method path` of a client that accepts `accept`.
async fn ask(app: &Router, method: &str, path: &str, accept: &'static str) -> Answer {
    let mut req = request(method, path, None, "");
    let accept = HeaderValue::from_static(accept);
    req.headers_mut().insert("accept", accept);
    exchange(app, req).await
}

/// Does the answer say that it depends on `Accept`?
fn varies(a: &Answer) -> bool {
    a.all("vary").join(",").to_lowercase().contains("accept")
}

#[tokio::test]
async fn a_browser_at_the_root_is_sent_to_the_admin_before_and_after_the_setup() {
    with_env(false, |env| async move {
        let app = common::app(&env);
        let a = ask(&app, "GET", "/", BROWSER).await;
        assert_eq!((a.status, a.all("location")), (303, vec!["/admin/"]));
        let program = ask(&app, "GET", "/", "application/json").await;
        assert_eq!(program.body["code"], "SETUP_REQUIRED", "{}", program.body);
    })
    .await;
    with_env(true, |env| async move {
        let app = common::app(&env);
        for method in ["GET", "HEAD"] {
            let a = ask(&app, method, "/", BROWSER).await;
            assert_eq!((a.status, a.all("location")), (303, vec!["/admin/"]));
            assert!(varies(&a), "{method}");
        }
        // Only the root: another path answers a browser as it answers everybody.
        let ping = ask(&app, "GET", "/server/ping", BROWSER).await;
        assert_eq!((ping.status, ping.body), (200, json!("pong")));
        // A method it does not have is refused by its name.
        let put = ask(&app, "PUT", "/server/ping", BROWSER).await;
        let told = "The method PUT is not allowed for /server/ping.";
        assert_eq!((put.status, &put.body["detail"]), (405, &json!(told)));
    })
    .await;
}

#[tokio::test]
async fn a_program_at_the_root_gets_the_names_and_two_addresses_that_answer() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let a = ask(&app, "GET", "/", "application/json").await;
        assert!(a.status == 200 && varies(&a), "{} {}", a.status, a.body);
        let links = json!({"info": "/server/info", "openapi": "/server/openapi"});
        let want = json!({"name": "Headla headless CMS", "project": "Headla Demo", "links": links});
        assert_eq!(a.body, json!({"data": want}));
        assert_eq!(send(&app, "GET", "/server/info", None, "").await.0, 200);
        let doc = ask(&app, "GET", "/server/openapi", "*/*").await;
        assert_eq!(doc.status, 200);
        assert_eq!(doc.all("content-type"), ["application/openapi+json"]);
        for path in ["/items/{collection}", "/server/openapi", "/"] {
            assert!(doc.body["paths"][path]["get"].is_object(), "{path}");
        }
        let named = doc.body["info"]["version"].as_str().unwrap_or("");
        assert_eq!(named, env!("CARGO_PKG_VERSION_MAJOR"), "never the build");
    })
    .await;
}

/// The names of the fields `/server/info` answers `token` with, in order.
async fn told(app: &Router, token: Option<&str>) -> Vec<String> {
    let (status, body) = send(app, "GET", "/server/info", token, "").await;
    assert_eq!(status, 200, "{body}");
    let fields = body["data"].as_object().into_iter().flatten();
    let mut names: Vec<String> = fields.map(|(name, _)| name.clone()).collect();
    names.sort();
    names
}

#[tokio::test]
async fn the_version_is_for_a_signed_in_person_who_may_read_the_settings() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let public = ["demo", "project"];
        assert_eq!(told(&app, None).await, public);
        let all = ["cache", "demo", "project", "storage", "version"];
        assert_eq!(told(&app, Some(&admin)).await, all);
        let author = sign_in(&app, "author@example.com", AUTHOR_PW).await;
        assert_eq!(told(&app, Some(&author)).await, public);
        let (counts, _) = send(&app, "GET", "/server/security-events", Some(&author), "").await;
        assert_eq!(counts, 403, "the same rule guards the event counts");
        // A grant for everybody is not a sign-in: a caller without a token still learns nothing of the server.
        let grant = json!({"role": headla_core::ANON_ROLE, "collection": "headla:settings", "privilege": "select", "effect": "allow"});
        let given = send(&app, "POST", "/permissions", Some(&admin), &grant.to_string()).await;
        assert_eq!(given.0, 200, "{}", given.1);
        assert_eq!(told(&app, None).await, public);
        assert_eq!(told(&app, Some(&author)).await, all);
    })
    .await;
}

#[tokio::test]
async fn a_refused_token_gets_the_public_answer_and_is_a_security_event() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let counted = || async {
            let uri = "/server/security-events";
            let (_, body): (u16, Value) = send(&app, "GET", uri, Some(&admin), "").await;
            body["data"]["authn_token_invalid"].as_u64().unwrap_or(0)
        };
        let before = counted().await;
        assert_eq!(told(&app, Some("not-a-token")).await, ["demo", "project"]);
        assert!(counted().await > before, "the refused token is counted");
        // So does a person whose role may not be used from this address (issue #1449).
        let author = sign_in(&app, "author@example.com", AUTHOR_PW).await;
        env.limit_role("author", "203.0.113.0/24").await.unwrap();
        let (refused, _) = send(&app, "GET", "/users/me", Some(&author), "").await;
        assert_eq!(refused, 403);
        assert_eq!(told(&app, Some(&author)).await, ["demo", "project"]);
    })
    .await;
}

/// Issue #1449. Closest existing test: `a_refused_token_gets_the_public_answer_and_is_a_security_event`, whose services cannot be made to
/// fail; only a refusal leaves the details out, a server that cannot tell who asks or what they may read says so.
#[tokio::test]
async fn a_failure_is_an_error_and_not_the_answer_for_everybody() {
    with_env(true, |env| async move {
        let (services, reads) = env.services_with_failing_reads();
        let app = common::app_over(Arc::new(services));
        let admin = sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let ask = || send(&app, "GET", "/server/info", Some(&admin), "");
        // The first read is for the token, the second for the right to the settings.
        for after in [0, 1] {
            reads.fail(after, 1);
            let (status, body) = ask().await;
            assert_eq!((status, reads.left()), (500, 0), "{after}: {body}");
            assert_eq!(body["code"], "INTERNAL_ERROR", "{body}");
            // The reference is given where the cause is logged.
            assert!(body["reference"].is_string(), "{body}");
            reads.fail_with(ApiError::TookTooLong, after, 1);
            assert_eq!(ask().await.0, 503, "{after}");
        }
        // A caller without a token needs neither read.
        reads.fail(0, 1);
        assert_eq!(told(&app, None).await, ["demo", "project"]);
        assert_eq!(reads.left(), 1);
        reads.fail(0, 0);
        assert_eq!(told(&app, Some(&admin)).await.len(), 5);
    })
    .await;
}
