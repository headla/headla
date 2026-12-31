//! Helpers for the tests of signing in with a provider (issue #127): a fake provider on this machine, the provider turned on through
//! the API, and the walk of a browser through the flow (start, the provider, the callback), step by step so a test can break any step.

use super::{send, send_with, token, turn_on, Answer, Services};
use headla_testkit::provider_server::{FakeProvider, Person};
use headla_testkit::PUBLIC_URL;
use headla_testkit::{Env, EDITOR_PW};
use serde_json::{json, Value};

/// The name of the cookie that ties a flow to the browser (the project is served over plain http here).
pub const FLOW: &str = "headla_flow";
/// The refresh cookie, over plain http.
pub const REFRESH: &str = "headla_refresh";

/// Services, a provider on this machine and an administrator's access token.
pub struct Rig {
    pub s: Services,
    pub idp: FakeProvider,
    pub admin: String,
}

/// What the browser holds between the start and the callback.
pub struct Begun {
    pub authorize: String,
    pub binding: String,
}

/// A started provider, the services, and the administrator signed in.
pub async fn rig(env: &Env) -> Rig {
    rig_on(std::sync::Arc::new(env.offline_services())).await
}

/// The same on the services `s` (for example ones that count on Redis).
pub async fn rig_on(s: Services) -> Rig {
    let idp = FakeProvider::start().await.unwrap();
    let admin = super::token(&s, "admin@example.com", headla_testkit::ADMIN_PW).await;
    Rig { s, idp, admin }
}

/// The value of the cookie `name` that a response sets.
pub fn set_cookie(a: &Answer, name: &str) -> Option<String> {
    a.header("set-cookie")
        .iter()
        .find_map(|c| c.strip_prefix(&format!("{name}=")))
        .and_then(|rest| rest.split(';').next())
        .filter(|v| !v.is_empty())
        .map(String::from)
}

/// Turn a provider on with the fake provider as its server; `more` adds settings (sign-up, role, domains).
pub async fn enable(rig: &Rig, id: &str, more: Value) -> Answer {
    let mut body = json!({"enabled": true, "client_id": "client-1", "client_secret": "secret-1",
                          "issuer": rig.idp.base()});
    if let Some(extra) = more.as_object() {
        for (k, v) in extra {
            body[k] = v.clone();
        }
    }
    let path = format!("/auth/providers/{id}");
    send_with(&rig.s, "PUT", &path, Some(&rig.admin), body, &[]).await
}

/// Start signing in: the address of the provider, and the cookie.
pub async fn begin(rig: &Rig, id: &str) -> Begun {
    let a = send_with(
        &rig.s,
        "POST",
        &format!("/auth/{id}/start"),
        None,
        json!({}),
        &[],
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.body);
    Begun {
        authorize: a.body["data"]["redirect"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        binding: set_cookie(&a, FLOW).unwrap_or_default(),
    }
}

/// The browser comes back to the callback address the provider gave, with this cookie (if any).
pub async fn come_back(rig: &Rig, callback: &str, binding: Option<&str>) -> Answer {
    let path = callback.strip_prefix(PUBLIC_URL).unwrap_or(callback);
    let jar = binding.map(|b| format!("{FLOW}={b}"));
    let headers: Vec<(&str, &str)> = jar.iter().map(|j| ("cookie", j.as_str())).collect();
    send_with(&rig.s, "GET", path, None, Value::Null, &headers).await
}

/// The whole sign-in: start, the person agrees at the provider, the callback.
pub async fn sign_in(rig: &Rig, id: &str) -> Answer {
    let b = begin(rig, id).await;
    let callback = rig.idp.approve(&b.authorize).unwrap_or_default();
    come_back(rig, &callback, Some(&b.binding)).await
}

/// The access token of the browser a callback signed in (what the admin does when it opens: it refreshes with the cookie).
pub async fn access_of(rig: &Rig, callback: &Answer) -> Option<String> {
    let refresh = set_cookie(callback, REFRESH)?;
    let jar = format!("{REFRESH}={refresh}");
    let headers = [
        ("cookie", jar.as_str()),
        ("x-headla-csrf", "1"),
        ("host", "127.0.0.1:8800"),
        ("sec-fetch-site", "same-origin"),
    ];
    let a = send_with(&rig.s, "POST", "/auth/refresh", None, json!({}), &headers).await;
    a.body["data"]["access_token"].as_str().map(String::from)
}

/// Where a callback sent the browser.
pub fn landed(a: &Answer) -> String {
    assert_eq!(a.status, 303, "{}", a.body);
    a.first("location")
}

/// The ticket a callback left in the fragment (`#name=...`).
pub fn ticket(a: &Answer, name: &str) -> String {
    landed(a)
        .split_once(&format!("#{name}="))
        .map(|(_, t)| t.to_string())
        .unwrap_or_default()
}

/// What `GET /auth/identities` says of the signed-in person.
pub async fn identities(rig: &Rig, access: &str) -> Value {
    let a = send_with(
        &rig.s,
        "GET",
        "/auth/identities",
        Some(access),
        Value::Null,
        &[],
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.body);
    a.body["data"].clone()
}

/// One raw request to the token endpoint of the fake provider with a form body (no client library: the test chooses every byte).
pub async fn raw_token_request(rig: &Rig, form: &str) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let host = rig.idp.base().trim_start_matches("http://").to_string();
    let request = format!(
        "POST /token HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{form}",
        form.len()
    );
    let mut stream = tokio::net::TcpStream::connect(&host).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0)
}

pub async fn count(env: &Env, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

pub async fn verify(env: &Env, email: &str) {
    sqlx::query("UPDATE headla_users SET email_verified = true WHERE email = $1")
        .bind(email)
        .execute(&env.db.pool)
        .await
        .unwrap();
}

/// The editor signs in with the password and links a provider account (any email at the provider), as the profile page does.
pub async fn link_editor(rig: &Rig, id: &str, subject: &str) -> String {
    link(rig, id, subject, ("editor@example.com", EDITOR_PW)).await
}

/// The person with `(email, password)` signs in with the password and links the provider account `subject`; their access token.
pub async fn link(rig: &Rig, id: &str, subject: &str, (email, password): (&str, &str)) -> String {
    rig.idp
        .sign_in_as(Person::new(subject, "other@example.com"));
    let access = token(&rig.s, email, password).await;
    let body = json!({"provider": id, "password": password});
    let start = send(&rig.s, "POST", "/auth/identities/link", Some(&access), body).await;
    assert_eq!(start.status, 200, "{}", start.body);
    let url = start.body["data"]["redirect"].as_str().unwrap().to_string();
    let binding = set_cookie(&start, FLOW).unwrap();
    let callback = rig.idp.approve(&url).unwrap();
    let back = come_back(rig, &callback, Some(&binding)).await;
    assert_eq!(landed(&back), format!("/admin/?linked={id}"));
    access
}

/// The editor has linked Google and turned two-factor sign-in on, then signs in with Google: (secret, the ticket that waits for the code).
pub async fn waiting(rig: &Rig) -> (String, String) {
    enable(rig, "google", json!({})).await;
    let mut access = link_editor(rig, "google", "g-1").await;
    let (secret, _) = turn_on(&rig.s, &mut access).await;
    let a = sign_in(rig, "google").await;
    assert!(landed(&a).starts_with("/admin/#pending="), "{}", landed(&a));
    assert!(
        set_cookie(&a, REFRESH).is_none(),
        "no session before the code"
    );
    (secret, ticket(&a, "pending"))
}

/// Prove who the person is again by signing in with the provider the account has: the ticket that comes back in the address.
pub async fn fresh_ticket(rig: &Rig, access: &str) -> String {
    let body = json!({"provider": "google"});
    let start = send(&rig.s, "POST", "/auth/identities/fresh", Some(access), body).await;
    if start.status != 200 {
        return String::new();
    }
    let binding = set_cookie(&start, FLOW).unwrap_or_default();
    let url = start.body["data"]["redirect"].as_str().unwrap_or("");
    let callback = rig.idp.approve(url).unwrap_or_default();
    ticket(&come_back(rig, &callback, Some(&binding)).await, "fresh")
}
