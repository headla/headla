//! Helpers shared by the HTTP integration tests.

#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

pub mod api;
pub mod broken_schema;
pub mod capture;
#[cfg(unix)]
pub mod compose;
pub mod cookies;
pub mod database_account;
pub mod documented;
pub mod edge;
pub mod hidden;
pub mod known_tokens;
pub mod large_file;
pub mod links;
pub mod model_export;
pub mod policies;
pub mod pretending;
pub mod providers;
#[cfg(unix)]
pub mod running;
pub mod security;
pub mod socket;
pub mod stuck_sessions;
pub mod uploads;
pub mod wait;

pub type Services = Arc<headla_services::Services>;

/// What one request answered: status, the `Retry-After` header and the body.
pub struct Answer {
    pub status: u16,
    pub retry_after: Option<String>,
    pub body: Value,
    /// Every response header: (lower-case name, value).
    pub headers: Vec<(String, String)>,
}

impl Answer {
    /// The values of the response header `name`.
    pub fn header(&self, name: &str) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .collect()
    }

    /// The first value of the response header `name`, or "".
    pub fn first(&self, name: &str) -> String {
        self.header(name).into_iter().next().unwrap_or_default()
    }
}

pub async fn send(
    s: &Services,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> Answer {
    send_with(s, method, uri, token, body, &[]).await
}

/// Like `send`, with extra request headers (a `User-Agent`, say).
pub async fn send_with(
    s: &Services,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
    headers: &[(&str, &str)],
) -> Answer {
    send_via(s, &Via::default(), (method, uri), (token, body), headers).await
}

/// How a request reaches the app: with the edge settings of a started server (trusted proxies,
/// rate limits) and from a peer address, as the socket would tell it.
#[derive(Default)]
pub struct Via {
    pub edge: Option<headla_api::Edge>,
    pub peer: Option<&'static str>,
}

/// One request through the whole app, `Via` an edge and a peer.
pub async fn send_via(
    s: &Services,
    via: &Via,
    (method, uri): (&str, &str),
    (token, body): (Option<&str>, Value),
    headers: &[(&str, &str)],
) -> Answer {
    let mut req = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    // A body is JSON unless the test says otherwise.
    let typed = headers
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("content-type"));
    if !text.is_empty() && !typed {
        req = req.header("content-type", "application/json");
    }
    let mut req = req.body(Body::from(text)).unwrap();
    if let Some(peer) = via
        .peer
        .and_then(|p| p.parse::<std::net::SocketAddr>().ok())
    {
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
    }
    let service = match &via.edge {
        Some(edge) => headla::service_with(s.clone(), edge.clone()),
        None => headla::service(s.clone()),
    };
    let resp = service.oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let headers = headla_testkit::http::header_pairs(resp.headers());
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let answer = Answer {
        status,
        retry_after,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        headers,
    };
    let kind = answer.first("content-type");
    documented::check(method, uri, (status, &kind), &answer.body);
    answer
}

pub async fn login(s: &Services, email: &str, password: &str) -> Answer {
    let body = json!({"email": email, "password": password});
    send(s, "POST", "/auth/login", None, body).await
}

pub async fn access_token(s: &Services, email: &str, password: &str) -> String {
    let a = login(s, email, password).await;
    a.body["data"]["access_token"].as_str().unwrap().to_string()
}

/// Wait until `n` messages were written, at most the shared worker limit (issues #356, #434). Returns as
/// soon as they are there, and fails here, naming the count, when fewer came.
pub async fn mails(env: &headla_testkit::Env, n: usize) -> Vec<String> {
    use headla_testkit::wait::{at_least, WORKER};
    at_least("mails", n, WORKER, || env.mails()).await
}

pub const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0";
pub const CHROME: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// A signed-in session: its access token and refresh token.
pub struct Signed {
    pub access: String,
    pub refresh: String,
}

pub async fn sign_in(s: &Services, email: &str, password: &str, agent: &str) -> Signed {
    let body = json!({"email": email, "password": password});
    let a = send_with(
        s,
        "POST",
        "/auth/login",
        None,
        body,
        &[("user-agent", agent)],
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.body);
    let text = |k: &str| a.body["data"][k].as_str().unwrap_or("").to_string();
    Signed {
        access: text("access_token"),
        refresh: text("refresh_token"),
    }
}

pub async fn me(s: &Services, access: &str) -> Answer {
    send(s, "GET", "/users/me", Some(access), Value::Null).await
}

pub async fn refresh(s: &Services, refresh: &str) -> Answer {
    send(
        s,
        "POST",
        "/auth/refresh",
        None,
        json!({"refresh_token": refresh}),
    )
    .await
}

pub fn code(a: &Answer) -> Value {
    a.body["code"].clone()
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub async fn token(s: &Services, email: &str, password: &str) -> String {
    let a = login(s, email, password).await;
    let token = &a.body["data"]["access_token"];
    token.as_str().unwrap_or("").to_string()
}

/// Set two-factor sign-in up for the person behind `access`: (secret, recovery codes). Turning it on ends the person's sessions
/// and renews this one (#781): `access` becomes the new access token from the answer.
pub async fn turn_on(s: &Services, access: &mut String) -> (String, Vec<String>) {
    let setup = send(
        s,
        "POST",
        "/auth/2fa/setup",
        Some(access.as_str()),
        Value::Null,
    )
    .await;
    assert_eq!(setup.status, 200, "{}", setup.body);
    let data = &setup.body["data"];
    assert!(data["qr_svg"].as_str().unwrap_or("").contains("<svg"));
    assert!(data["uri"]
        .as_str()
        .unwrap_or("")
        .starts_with("otpauth://totp/"));
    let secret = data["secret"].as_str().unwrap_or("").to_string();
    let typed = headla_services::auth::twofactor::current_code(&secret)
        .await
        .unwrap_or_default();
    let on = send(
        s,
        "POST",
        "/auth/2fa/enable",
        Some(access.as_str()),
        json!({"code": typed}),
    )
    .await;
    assert_eq!(on.status, 200, "{}", on.body);
    let caching = on.header("cache-control");
    assert_eq!(caching, ["no-store"], "one header (#889)");
    let codes = on.body["data"]["recovery_codes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let codes: Vec<String> = codes
        .iter()
        .filter_map(|c| c.as_str().map(String::from))
        .collect();
    assert_eq!(codes.len(), 10);
    // A missing or "ended" session is a failure here, never an empty token that fails a later call with an unrelated 401.
    let renewed = on.body["data"]["session"]["access_token"].as_str();
    let renewed = renewed.filter(|t| !t.is_empty());
    assert!(renewed.is_some(), "no renewed access token: {}", on.body);
    *access = renewed.unwrap_or_default().to_string();
    (secret, codes)
}

pub async fn login_with(s: &Services, email: &str, password: &str, otp: &str) -> Answer {
    let body = json!({"email": email, "password": password, "otp": otp});
    send(s, "POST", "/auth/login", None, body).await
}

/// A request without a body, with a bearer token.
pub async fn call(s: &Services, method: &str, uri: &str, token: &str) -> Answer {
    send(s, method, uri, Some(token), Value::Null).await
}

/// A code for the current 30 seconds that can be used: the step that setup or an earlier
/// sign-in used up is made usable again first (a code works once per step, and a code only
/// lives for its own step).
pub async fn next_code(env: &headla_testkit::Env, secret: &str) -> String {
    let _ = sqlx::query("UPDATE headla_users SET totp_last_step = 0")
        .execute(&env.db.pool)
        .await;
    headla_services::auth::twofactor::current_code(secret)
        .await
        .unwrap_or_default()
}
