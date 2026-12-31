//! The REST API through the real router: routes, status codes and JSON shapes.

mod common;

use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// (status, body) of one request through the whole app; a success answer is checked against the OpenAPI document (#829).
async fn call(
    services: Arc<headla_services::Services>,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: &str,
) -> (u16, Value) {
    let (status, _, v) = common::documented::call(services, (method, uri), token, body).await;
    (status, v)
}

/// The services of `env` and an access token of the administrator, signed in through the router.
async fn as_admin(env: &headla_testkit::Env) -> (Arc<headla_services::Services>, String) {
    let s = Arc::new(env.offline_services());
    let login = json!({"email": "admin@example.com", "password": ADMIN_PW}).to_string();
    let (_, v) = call(s.clone(), "POST", "/auth/login", None, &login).await;
    let token = v["data"]["access_token"].as_str().unwrap().to_string();
    (s, token)
}

fn code(v: &Value) -> &str {
    v["code"].as_str().unwrap_or("")
}

/// Issue #756: `page=0` answers the same rows as `page=1`, as it always did; `page=2` answers the next rows.
async fn page_zero_is_page_one(s: &Arc<headla_services::Services>) {
    let mut ids = vec![];
    for page in [0, 1, 2] {
        let uri = format!("/items/articles?fields=id&sort=id&limit=2&page={page}");
        let (st, v) = call(s.clone(), "GET", &uri, None, "").await;
        assert_eq!(st, 200, "{uri}: {v}");
        ids.push(v["data"].clone());
    }
    assert_eq!(ids[0], ids[1]);
    assert_ne!(ids[1], ids[2]);
    assert_eq!(ids[1].as_array().map(Vec::len), Some(2), "{ids:?}");
}

#[tokio::test]
async fn routes_status_codes_and_shapes() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (st, v) = call(
            s.clone(),
            "GET",
            "/items/articles/?fields=title&limit=2&count=matching",
            None,
            "",
        )
        .await;
        assert_eq!(
            (
                st,
                v["data"].as_array().map(|a| a.len()),
                v["count"]["matching"].clone()
            ),
            (200, Some(2), json!(3))
        );
        let (st, v) = call(
            s.clone(),
            "POST",
            "/items/articles",
            None,
            r#"{"title": "x"}"#,
        )
        .await;
        assert_eq!((st, code(&v)), (403, "PERMISSION_DENIED"));
        let (st, v) = call(s.clone(), "GET", "/items/articles?limit=ten", None, "").await;
        assert_eq!((st, code(&v)), (400, "INVALID_QUERY_PARAMETER"));
        page_zero_is_page_one(&s).await;
        // Issue #770: a page whose offset does not fit is a 400, not a panic or a wrapped offset.
        let uri = "/items/articles?page=9223372036854775807&limit=1000";
        let (st, v) = call(s.clone(), "GET", uri, None, "").await;
        assert_eq!((st, code(&v)), (400, "INVALID_QUERY_PARAMETER"), "{v}");
        let (st, v) = call(s.clone(), "GET", "/nowhere", Some("not-a-token"), "").await;
        assert_eq!((st, code(&v)), (401, "INVALID_TOKEN"));
        let (st, v) = call(s.clone(), "PUT", "/items/articles", None, "").await;
        assert_eq!((st, code(&v)), (405, "UNSUPPORTED_METHOD"));
        let (st, v) = call(s.clone(), "POST", "/auth/login", None, "{bad").await;
        assert_eq!((st, code(&v)), (400, "INVALID_BODY"));
        let (st, v) = call(s.clone(), "GET", "/server/ping", None, "").await;
        assert_eq!((st, v), (200, json!("pong")));
    })
    .await;
}

#[tokio::test]
async fn signed_in_writes_through_http() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let login = json!({"email": "editor@example.com", "password": EDITOR_PW}).to_string();
        let (st, v) = call(s.clone(), "POST", "/auth/login", None, &login).await;
        assert_eq!(st, 200);
        let token = v["data"]["access_token"].as_str().unwrap().to_string();
        let t = Some(token.as_str());
        let (st, v) = call(
            s.clone(),
            "POST",
            "/items/articles",
            t,
            r#"{"title": "Http", "slug": "http"}"#,
        )
        .await;
        let id = v["data"]["id"].as_i64().unwrap();
        assert_eq!((st, v["data"]["status"].clone()), (200, json!("draft")));
        let uri = format!("/items/articles/{id}");
        let (st, v) = call(s.clone(), "PATCH", &uri, t, r#"{"views": 3}"#).await;
        assert_eq!((st, v["data"]["views"].clone()), (200, json!(3)));
        let (st, _) = call(s.clone(), "DELETE", &uri, t, "").await;
        assert_eq!(st, 204);
        let (st, v) = call(s.clone(), "GET", "/users", t, "").await;
        assert_eq!((st, code(&v)), (403, "PERMISSION_DENIED"));
        let (st, v) = call(s.clone(), "GET", "/users/me", t, "").await;
        assert_eq!(
            (st, v["data"]["can_manage"]["schema"].clone()),
            (200, json!(false))
        );
    })
    .await;
}

/// Issue #544: what the editor may do, from the same rules; no system area, and no answer without a sign-in. These checks were part of
/// `signed_in_writes_through_http` (the closest test, which signs the editor in the same way); with them it ran past 50 lines.
#[tokio::test]
async fn signed_in_abilities_through_http() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let login = json!({"email": "editor@example.com", "password": EDITOR_PW}).to_string();
        let (_, v) = call(s.clone(), "POST", "/auth/login", None, &login).await;
        let token = v["data"]["access_token"].as_str().unwrap().to_string();
        let t = Some(token.as_str());
        let (st, v) = call(s.clone(), "GET", "/users/me/abilities", t, "").await;
        let held = |on: &str| {
            let list = v["data"]["granted"].as_array().cloned().unwrap_or_default();
            list.into_iter()
                .find(|g| g["on"] == on)
                .map(|g| g["privileges"].clone())
        };
        let all = json!(["select", "insert", "update", "delete"]);
        assert_eq!((st, held("articles")), (200, Some(all)));
        assert_eq!(held("site_settings"), Some(json!(["select", "update"])));
        assert_eq!(
            (held("headla:schema"), held("headla:settings")),
            (None, None)
        );
        assert_eq!(v["data"]["superuser"], json!(false));
        // Without a sign-in it is refused as `/users/me` is.
        let (st, v) = call(s.clone(), "GET", "/users/me/abilities", None, "").await;
        assert_eq!((st, code(&v)), (403, "PERMISSION_DENIED"));
    })
    .await;
}

#[tokio::test]
async fn activity_entries_carry_the_changed_values_and_filter() {
    with_env(true, |env| async move {
        let (s, token) = as_admin(&env).await;
        let t = Some(token.as_str());
        let (st, _) = call(
            s.clone(),
            "PATCH",
            "/items/articles/1",
            t,
            r#"{"title": "Via HTTP"}"#,
        )
        .await;
        assert_eq!(st, 200);
        let (st, v) = call(
            s.clone(),
            "GET",
            "/activity?collection=articles&item=1&limit=1",
            t,
            "",
        )
        .await;
        let entry = &v["data"][0];
        assert_eq!((st, entry["action"].clone()), (200, json!("update")));
        assert_eq!(entry["after"]["title"], json!("Via HTTP"));
        assert!(entry["before"]["title"].is_string());
        assert_eq!(
            entry["request_id"].as_str().map(str::len),
            Some(36),
            "the request's uuid"
        );
        let (st, v) = call(s.clone(), "GET", "/activity?action=no-such-action", t, "").await;
        assert_eq!((st, v["data"].as_array().map(Vec::len)), (200, Some(0)));
        let (st, v) = call(s.clone(), "GET", "/activity?from=2026-02-30", t, "").await;
        assert_eq!((st, code(&v)), (400, "INVALID_QUERY_PARAMETER"));
    })
    .await;
}

#[tokio::test]
async fn collections_carry_an_icon_and_a_colour() {
    with_env(true, |env| async move {
        let (s, token) = as_admin(&env).await;
        let t = Some(token.as_str());
        let patch = r##"{"meta": {"icon": "book-open", "color": "#E8590C"}}"##;
        let (st, _) = call(s.clone(), "PATCH", "/collections/articles", t, patch).await;
        assert_eq!(st, 200);
        let (_, v) = call(s.clone(), "GET", "/collections/articles", t, "").await;
        assert_eq!(
            (
                v["data"]["meta"]["icon"].clone(),
                v["data"]["meta"]["color"].clone()
            ),
            (json!("book-open"), json!("#E8590C"))
        );
        let (st, v) = call(
            s.clone(),
            "PATCH",
            "/collections/articles",
            t,
            r#"{"meta": {"color": "teal"}}"#,
        )
        .await;
        assert_eq!((st, code(&v)), (400, "INVALID_BODY"));
    })
    .await;
}
