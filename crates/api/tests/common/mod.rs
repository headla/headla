//! What the router tests of this crate share (`abilities.rs`, `model_fields.rs`, `model_answers.rs`, `renewal.rs`, …): the API
//! router over a test environment's services, one request through it, and the check of every success answer against the
//! OpenAPI document (issue #829, the same `Documented` check as the tests of `headla`).

// Each test binary uses only some of these helpers.
#![allow(dead_code)]

use headla_api::{AppState, Edge};
use headla_services::Services;
use headla_testkit::http::conform::Documented;
use headla_testkit::http::{answer, request};
use headla_testkit::Env;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;
use utoipa::OpenApi;

/// The document of this crate's tests, built once per test binary.
pub static DOC: Documented =
    Documented::new(|| serde_json::to_value(headla_api::ApiDoc::openapi()).unwrap_or_default());

/// The API router of this crate over `env`'s services, without the outer app.
pub fn app(env: &Env) -> axum::Router {
    app_with(env, axum::Router::new())
}

/// [`app`] with `extra` routes served next to the API, as the web admin is.
pub fn app_with(env: &Env, extra: axum::Router<AppState>) -> axum::Router {
    router(Arc::new(env.offline_services()), extra)
}

/// [`app`] over services a test made itself.
pub fn app_over(services: Arc<Services>) -> axum::Router {
    router(services, axum::Router::new())
}

fn router(services: Arc<Services>, extra: axum::Router<AppState>) -> axum::Router {
    let edge = Edge::standard(&services);
    headla_api::router(AppState { services, edge }, extra)
}

/// (status, content type, body) of the answer `resp` to `method uri`; a JSON success answer must fit the document.
pub async fn read(method: &str, uri: &str, resp: axum::response::Response) -> (u16, String, Value) {
    let (status, kind, v) = answer(resp).await;
    DOC.check(method, uri, (status, &kind), &v);
    (status, kind, v)
}

/// (status, body) of one request (made with `headla_testkit::http::request`) through `app`.
pub async fn call(app: &axum::Router, req: axum::http::Request<axum::body::Body>) -> (u16, Value) {
    let (method, uri) = (req.method().to_string(), req.uri().to_string());
    let (status, _, v) = read(&method, &uri, app.clone().oneshot(req).await.unwrap()).await;
    (status, v)
}

/// (status, body) of `method path` with the text `body`, sent with `token`.
pub async fn send(
    app: &axum::Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: &str,
) -> (u16, Value) {
    call(app, request(method, path, token, body)).await
}

/// The access token of `email`, who signs in with `password`.
pub async fn sign_in(app: &axum::Router, email: &str, password: &str) -> String {
    let login = serde_json::json!({"email": email, "password": password}).to_string();
    let (st, v) = send(app, "POST", "/auth/login", None, &login).await;
    assert_eq!(st, 200, "{email} signs in: {v}");
    v["data"]["access_token"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// The router over `env`'s services, and the access token of its demo administrator.
pub async fn as_admin(env: &Env) -> (axum::Router, String) {
    let app = app(env);
    let admin = sign_in(&app, "admin@example.com", headla_testkit::ADMIN_PW).await;
    (app, admin)
}

/// One answer with its headers: its status, its headers (lower-case name, value) and its JSON body.
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

impl Answer {
    /// Every value of the header `name`.
    pub fn all(&self, name: &str) -> Vec<&str> {
        let named = self.headers.iter().filter(|(n, _)| n == name);
        named.map(|(_, v)| v.as_str()).collect()
    }
}

/// The answer to `req` through `app`, with its headers.
pub async fn exchange(app: &axum::Router, req: axum::http::Request<axum::body::Body>) -> Answer {
    let (method, uri) = (req.method().to_string(), req.uri().to_string());
    let resp = app.clone().oneshot(req).await.unwrap();
    let headers = headla_testkit::http::header_pairs(resp.headers());
    let (status, _, body) = read(&method, &uri, resp).await;
    Answer {
        status,
        headers,
        body,
    }
}
