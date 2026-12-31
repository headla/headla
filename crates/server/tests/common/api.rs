//! Calls of the API shared by the server tests that build a schema (issue #533): a call that must succeed, the SQL of a
//! preview, and collections with number keys.

use super::{access_token, send, Services};
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The services of `env` without the network, and an access token of the demo administrator.
pub async fn as_admin(env: &headla_testkit::Env) -> (Services, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    (s, admin)
}

/// The services of `env` without the network, and access tokens of the demo administrator and the demo author.
pub async fn as_admin_and_author(env: &headla_testkit::Env) -> (Services, String, String) {
    let (s, admin) = as_admin(env).await;
    let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
    (s, admin, author)
}

/// The services of `env` without the network, and access tokens of the demo administrator and the demo editor.
pub async fn as_admin_and_editor(env: &headla_testkit::Env) -> (Services, String, String) {
    let (s, admin) = as_admin(env).await;
    let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
    (s, admin, editor)
}

/// Sends `body` to `method uri` as `token`, asserts the call succeeded and returns its `data`.
pub async fn ok(s: &Services, method: &str, uri: &str, token: &str, body: Value) -> Value {
    let a = send(s, method, uri, Some(token), body).await;
    assert!(a.status < 300, "{method} {uri}: {} {:?}", a.status, a.body);
    a.body["data"].clone()
}

/// The statements of a preview's answer (`sql`), in order.
pub fn sql_of(answer: &Value) -> Vec<String> {
    texts(&answer["sql"], Value::as_str)
}

/// The texts of the list `list`, each read from its entry with `pick` (an entry without one is left out).
pub fn texts(list: &Value, pick: impl Fn(&Value) -> Option<&str>) -> Vec<String> {
    list.as_array()
        .map(|a| a.iter().filter_map(|v| pick(v).map(String::from)).collect())
        .unwrap_or_default()
}

/// The fields the errors of an answer's body name, in order.
pub fn error_fields(body: &Value) -> Vec<String> {
    texts(&body["errors"], |e| e["field"].as_str())
}

/// Makes each collection of `list` (name, its one text field) with number keys: the tests read items by their counter
/// (1, 2, …) and in key order, as every collection made before ID types (issue #286); without an ID type the keys are random
/// UUIDs.
pub async fn collections(s: &Services, admin: &str, list: &[(&str, &str)]) {
    for (name, field) in list {
        let body = json!({"collection": name, "meta": {"id_type": "number"}, "fields": [{"field": field, "type": "string"}]});
        ok(s, "POST", "/collections", admin, body).await;
    }
}

/// A new role with no grant at all and one person in it, made by `admin` through the API; returns the person's token.
/// The email comes from the role's name, so each new role in one environment has its own person (issue #769).
pub async fn person_in_new_role(s: &Services, admin: &str, role: &str) -> String {
    let made = send(s, "POST", "/roles", Some(admin), json!({"name": role})).await;
    let email = format!("in-{}@example.com", role.to_lowercase().replace(' ', "-"));
    let pw = "a person in a new role 4417";
    let new = json!({"email": email, "password": pw, "roles": [made.body["data"]["id"]]});
    let r = send(s, "POST", "/users", Some(admin), new).await;
    let bodies = format!("role: {}, person: {}", made.body, r.body);
    assert_eq!((made.status, r.status), (200, 200), "{bodies}");
    access_token(s, &email, pw).await
}
