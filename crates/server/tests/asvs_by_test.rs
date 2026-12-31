//! ASVS 5.0.0 requirements that were true by design and are now held by a test (issue #87), through
//! the real app and PostgreSQL: no GET changes data (V3.5.3), no password hint or question exists
//! (V6.4.2), a password never ages (V6.2.10), the refresh cookie is small (V3.3.5) and an unknown
//! file of the admin is a 404 (V14.2.5).

mod common;

use common::{access_token, login, send, send_via, Services, Via};
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use serde_json::Value;
use std::sync::Arc;
use utoipa::OpenApi;

/// A digest of every table of the test schema, except the two that record use (`last_active` of a
/// session, `last_used` of an API token): table name and the md5 of its rows.
async fn digests(env: &Env) -> Vec<(String, String)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = $1 AND table_type = 'BASE TABLE'
           AND table_name NOT IN ('headla_sessions', 'headla_api_tokens') ORDER BY 1",
    )
    .bind(&env.schema)
    .fetch_all(&env.db.pool)
    .await
    .unwrap();
    let mut out = vec![];
    for t in tables {
        let sql = format!(
            "SELECT md5(coalesce(string_agg(x::text, '|' ORDER BY x::text), '')) FROM \"{t}\" x"
        );
        let digest: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        out.push((t, digest));
    }
    out
}

/// V3.5.3: sensitive functions use methods other than GET. Every documented `GET` that takes no
/// path parameter is called as an administrator, and no table of the database changes.
#[tokio::test]
async fn no_get_changes_anything() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let doc = serde_json::to_value(headla_api::ApiDoc::openapi()).unwrap();
        let paths: Vec<String> = doc["paths"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(p, item)| item.get("get").is_some() && !p.contains('{'))
            .map(|(p, _)| p.clone())
            .collect();
        assert!(paths.len() >= 15, "the documented GET routes: {paths:?}");
        let before = digests(&env).await;
        for path in &paths {
            let a = send_via(
                &s,
                &Via::default(),
                ("GET", path),
                (Some(&admin), Value::Null),
                &[],
            )
            .await;
            assert!(a.status < 500, "{path} answered {}", a.status);
        }
        assert_eq!(digests(&env).await, before, "a GET changed data");
    })
    .await;
}

/// Every key of a JSON value, at any depth.
fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.to_lowercase());
                keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| keys(i, out)),
        _ => {}
    }
}

/// What a hint or a secret question would be called.
const WORDS: [&str; 7] = [
    "hint",
    "question",
    "reminder",
    "answer",
    "security_q",
    "mother",
    "maiden",
];

/// No column of any `headla_` table is named like one of them.
async fn check_columns(env: &Env) {
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_schema = $1 AND table_name LIKE 'headla\\_%'",
    )
    .bind(&env.schema)
    .fetch_all(&env.db.pool)
    .await
    .unwrap();
    assert!(columns.len() > 50, "the search found the columns");
    for c in &columns {
        assert!(!WORDS.iter().any(|w| c.contains(w)), "column {c}");
    }
}

/// V6.4.2: there are no password hints or knowledge-based questions: nothing in the database that
/// could hold one, and nothing in what the API says about a person.
#[tokio::test]
async fn there_is_no_password_hint_or_secret_question_anywhere() {
    with_env(true, |env| async move {
        check_columns(&env).await;
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let me = send(&s, "GET", "/users/me", Some(&admin), Value::Null).await;
        let id = me.body["data"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        for path in [
            "/users",
            "/users/me",
            &format!("/users/{id}"),
            "/roles",
            "/auth/2fa",
            "/settings",
            "/auth/sessions",
        ] {
            let a = send(&s, "GET", path, Some(&admin), Value::Null).await;
            assert_eq!(a.status, 200, "{path}");
            let mut found = vec![];
            keys(&a.body, &mut found);
            assert!(!found.is_empty());
            for key in found {
                assert!(
                    !WORDS.iter().any(|w| key.contains(w)),
                    "{path} has the key {key}"
                );
            }
        }
    })
    .await;
}

/// V6.2.10: a password stays valid until it is compromised or changed. A person whose account and last
/// sign-in are ten years old signs in with the password they set, and nothing was changed to allow it.
#[tokio::test]
async fn a_password_does_not_age() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let hash = || async {
            sqlx::query_scalar::<_, String>("SELECT password_hash FROM headla_users WHERE email = 'editor@example.com'")
                .fetch_one(&env.db.pool)
                .await
                .unwrap()
        };
        let before = hash().await;
        sqlx::query("UPDATE headla_users SET last_access = now() - interval '10 years' WHERE email = 'editor@example.com'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let a = login(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(a.status, 200, "{}", a.body);
        assert_eq!(hash().await, before, "the password was not touched");
    })
    .await;
}

/// V3.3.5: a cookie's name and value together are under 4096 bytes. The refresh cookie holds a
/// 64-character token, whatever the person did.
#[tokio::test]
async fn the_refresh_cookie_is_far_below_the_limit() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let a = common::cookies::admin_login(&s, true, None).await;
        let cookies = a.header("set-cookie");
        assert!(!cookies.is_empty(), "the refresh cookie is set");
        for cookie in cookies {
            let pair = cookie.split(';').next().unwrap_or_default();
            assert!(pair.len() < 200, "{} bytes: {pair}", pair.len());
            let value = pair.split_once('=').map_or("", |(_, v)| v);
            assert_eq!(
                value.len(),
                64,
                "a token of 244 random bits as 64 hex characters"
            );
        }
    })
    .await;
}

/// V14.2.5: an unknown file with an extension is a 404 and is not cached; a path of the admin's own
/// router gets the app page, never cached; known files have the type of their extension.
#[tokio::test]
async fn an_unknown_file_of_the_admin_is_a_404_and_the_app_page_is_not_cached() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let via = Via::default();
        let get = |path: &'static str| {
            let (s, via) = (s.clone(), &via);
            async move { send_via(&s, via, ("GET", path), (None, Value::Null), &[]).await }
        };
        for missing in [
            "/admin/nothing.js",
            "/admin/fonts/missing.woff2",
            "/admin/x.html",
            "/admin/..%2f..%2fCargo.toml.txt",
            // V13.4.1: nothing of the source control is served.
            "/admin/.git/config",
        ] {
            let a = get(missing).await;
            assert_eq!(a.status, 404, "{missing}");
            assert!(
                a.header("cache-control")
                    .iter()
                    .all(|c| !c.contains("public")),
                "{missing}"
            );
        }
        let page = get("/admin/users/new").await;
        assert_eq!(page.status, 200);
        assert_eq!(page.header("cache-control"), ["no-cache"]);
        assert!(page.header("content-type")[0].starts_with("text/html"));
        // V13.4.3: the address of a folder is the app page, never a list of its files.
        let folder = get("/admin/lucide/").await;
        assert_eq!((folder.status, folder.body), (200, page.body.clone()));
        let css = get("/admin/headla.css").await;
        assert_eq!(css.status, 200);
        assert!(css.header("content-type")[0].starts_with("text/css"));
        assert_eq!(css.header("x-content-type-options"), ["nosniff"]);
    })
    .await;
}
