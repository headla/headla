//! Hidden items that look missing, API tokens that run under their role, and
//! server errors that show only a reference; through the real router and PostgreSQL.

use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

mod common;
use common::{access_token, send, Services};

#[tokio::test]
async fn an_item_hidden_by_a_row_policy_looks_like_a_missing_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        // A draft without an author: the author role sees published or own articles only.
        let made = send(
            &s,
            "POST",
            "/items/articles",
            Some(&admin),
            json!({"title": "Secret", "slug": "secret"}),
        )
        .await;
        let id = made.body["data"]["id"].as_i64().unwrap();
        let hidden = format!("/items/articles/{id}");
        let missing = "/items/articles/987654";
        // (The author role has no delete grant; the service tests cover a hidden delete.)
        for method in ["GET", "PATCH"] {
            let body = if method == "PATCH" {
                json!({"title": "x"})
            } else {
                Value::Null
            };
            let a = send(&s, method, &hidden, Some(&author), body.clone()).await;
            let b = send(&s, method, missing, Some(&author), body).await;
            assert_eq!(a.status, 404, "{method} hidden");
            assert_eq!(b.status, 404, "{method} missing");
            assert_eq!(a.body["code"], "RESOURCE_NOT_FOUND");
            let (mut x, mut y) = (a.body.clone(), b.body.clone());
            x["instance"] = Value::Null;
            y["instance"] = Value::Null;
            assert_eq!(x, y, "{method}: same answer");
        }
        // The item is untouched, and the admin still sees it.
        let still = send(&s, "GET", &hidden, Some(&admin), Value::Null).await;
        assert_eq!(still.body["data"]["title"], "Secret");
        let not_a_number = send(&s, "GET", "/items/articles/abc", Some(&author), Value::Null).await;
        assert_eq!(not_a_number.status, 404);
    })
    .await;
}

/// Make a token for `role` as the admin; returns (id, secret).
async fn make_token(s: &Services, admin: &str, role: &str, extra: Value) -> (String, String) {
    let mut body = json!({"name": "Test", "role": role});
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    let made = send(s, "POST", "/tokens", Some(admin), body).await;
    assert_eq!(made.status, 201, "{}", made.body);
    let id = made.body["data"]["id"].as_str().unwrap().to_string();
    (
        id,
        made.body["data"]["secret"].as_str().unwrap().to_string(),
    )
}

#[tokio::test]
async fn a_token_reads_under_its_role_and_its_row_policies() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (_, secret) = make_token(&s, &admin, "author", Value::Null).await;
        assert!(secret.starts_with("hla_"));
        // A draft without an author: the author role sees published or own articles only.
        let new = json!({"title": "Hidden", "slug": "hidden"});
        let draft = send(&s, "POST", "/items/articles", Some(&admin), new).await;
        let draft_id = draft.body["data"]["id"].as_i64().unwrap();
        let uri = "/items/articles?limit=-1&fields=id,status";
        let list = send(&s, "GET", uri, Some(&secret), Value::Null).await;
        assert_eq!(list.status, 200);
        let rows = list.body["data"].as_array().unwrap();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r["status"] == "published"), "{rows:?}");
        assert!(rows.iter().all(|r| r["id"] != draft_id));
        // Issue #576: a token of a role with no grant reads the published articles, as the public does.
        let role = send(
            &s,
            "POST",
            "/roles",
            Some(&admin),
            json!({"name": "No grants"}),
        )
        .await;
        let role = role.body["data"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let (_, bare) = make_token(&s, &admin, &role, Value::Null).await;
        let public = send(&s, "GET", uri, None, Value::Null).await;
        let read = send(&s, "GET", uri, Some(&bare), Value::Null).await;
        assert_eq!(read.status, 200, "{}", read.body);
        assert_eq!(read.body["data"], public.body["data"]);
        assert!(!public.body["data"].as_array().unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn a_token_is_denied_what_its_role_may_not_do() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (_, secret) = make_token(&s, &admin, "author", Value::Null).await;
        let t = Some(secret.as_str());
        let del = send(&s, "DELETE", "/items/articles/1", t, Value::Null).await;
        let code = del.body["code"].clone();
        assert_eq!((del.status, code), (403, json!("PERMISSION_DENIED")));
        let users = send(&s, "GET", "/users", t, Value::Null).await;
        assert_eq!(users.status, 403);
        let tokens = send(&s, "GET", "/tokens", t, Value::Null).await;
        assert_eq!(tokens.status, 403);
        // A token can't make tokens either.
        let more = json!({"name": "x", "role": "author"});
        let nested = send(&s, "POST", "/tokens", t, more).await;
        assert_eq!(nested.status, 403);
        refused_by_a_row_policy(&s, &admin, t).await;
    })
    .await;
}

/// A token refused by a row policy is told which one (issue #578): a policy about the signed-in person says that a token is no person,
/// and any other policy, such as one that keeps the editor to drafts, is named by its own name. The article stays as it was.
async fn refused_by_a_row_policy(s: &Services, admin: &str, author_token: Option<&str>) {
    let drafts = json!({"role": "editor", "collection": "articles", "privilege": "update", "name": "drafts only",
        "using": {"status": {"_eq": "draft"}}});
    let saved = send(s, "POST", "/policies", Some(admin), drafts).await;
    assert!((200..300).contains(&saved.status), "{}", saved.body);
    let (_, editor) = make_token(s, admin, "editor", Value::Null).await;
    let taken = json!({"title": "Taken"});
    let by_author = send(s, "PATCH", "/items/articles/1", author_token, taken.clone()).await;
    let by_editor = send(s, "PATCH", "/items/articles/1", Some(&editor), taken).await;
    let detail = |a: &common::Answer| (a.status, a.body["detail"].clone());
    let own = "Not allowed by the row policies: this token's role may change only articles of the signed-in person, and an API token \
        is no person. Sign in to change your own articles.";
    assert_eq!(detail(&by_author), (403, json!(own)));
    let named = "Not allowed by the row policies of this token's role: \"drafts only\".";
    assert_eq!(detail(&by_editor), (403, json!(named)));
    let still = send(s, "GET", "/items/articles/1", Some(admin), Value::Null).await;
    assert_ne!(still.body["data"]["title"], "Taken");
    // A new article: the token is never asked for an author it could not be (a 403, not a 400 at a field).
    let new = json!({"title": "By a token", "slug": "by-a-token"});
    let added = send(s, "POST", "/items/articles", author_token, new).await;
    let add = "Not allowed by the row policies: this token's role may add only articles of the signed-in person, and an API token is \
        no person. Sign in to add your own articles.";
    assert_eq!(
        (detail(&added), added.body["errors"].clone()),
        ((403, json!(add)), json!([]))
    );
}

#[tokio::test]
async fn the_list_shows_the_last_use_and_revoking_stops_the_token_at_once() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (id, secret) = make_token(&s, &admin, "author", Value::Null).await;
        let t = Some(secret.as_str());
        let read = send(&s, "GET", "/items/articles", t, Value::Null).await;
        assert_eq!(read.status, 200);
        let listed = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
        let row = &listed.body["data"][0];
        let shown = (row["id"].as_str(), row["status"].as_str());
        assert_eq!(shown, (Some(id.as_str()), Some("active")));
        assert!(row["last_used"].is_string(), "{row}");
        assert!(
            !listed.body.to_string().contains(&secret),
            "never the secret"
        );
        let uri = format!("/tokens/{id}");
        let gone = send(&s, "DELETE", &uri, Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 204);
        let after = send(&s, "GET", "/items/articles", t, Value::Null).await;
        let code = after.body["code"].clone();
        assert_eq!((after.status, code), (401, json!("INVALID_TOKEN")));
        let again = send(&s, "DELETE", &uri, Some(&admin), Value::Null).await;
        assert_eq!(again.status, 404);
        let listed = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
        assert_eq!(listed.body["data"][0]["status"], "revoked");
    })
    .await;
}

#[tokio::test]
async fn an_expired_token_is_refused_and_the_secret_is_stored_only_as_a_hash() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (id, secret) = make_token(
            &s,
            &admin,
            "editor",
            json!({"expires": "2999-12-31T17:29:59Z"}),
        )
        .await;
        let ok = send(&s, "GET", "/items/articles", Some(&secret), Value::Null).await;
        assert_eq!(ok.status, 200);
        let listed = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
        assert_eq!(
            listed.body["data"][0]["expires"], "2999-12-31T17:29:59Z",
            "the end as chosen"
        );
        let stored: (String,) =
            sqlx::query_as("SELECT token_hash FROM headla_api_tokens WHERE id = $1")
                .bind(&id)
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        assert_eq!(stored.0.len(), 64);
        assert!(!stored.0.contains(&secret) && stored.0 != secret);
        sqlx::query(
            "UPDATE headla_api_tokens SET expires = now() - interval '1 day' WHERE id = $1",
        )
        .bind(&id)
        .execute(&env.db.pool)
        .await
        .unwrap();
        let late = send(&s, "GET", "/items/articles", Some(&secret), Value::Null).await;
        assert_eq!(
            (late.status, late.body["code"].clone()),
            (401, json!("TOKEN_EXPIRED"))
        );
        let bad = send(
            &s,
            "POST",
            "/tokens",
            Some(&admin),
            json!({"name": "x", "role": "editor", "expires": "2001-01-01T00:00:00Z"}),
        )
        .await;
        assert_eq!(
            (bad.status, bad.body["errors"][0]["field"].clone()),
            (400, json!("expires"))
        );
    })
    .await;
}

#[tokio::test]
async fn server_errors_show_only_a_reference() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // Break the database under the API: the answer must not say how.
        sqlx::query("ALTER TABLE headla_api_tokens RENAME TO headla_api_tokens_gone")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let a = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
        assert_eq!(a.status, 500, "{}", a.body);
        let text = a.body.to_string();
        for inside in ["headla_api_tokens", "relation", "SELECT", "sqlx"] {
            assert!(!text.contains(inside), "{inside} in {text}");
        }
        let reference = a.body["reference"].as_str().unwrap();
        assert_eq!(reference.len(), 36);
        assert!(a.body["detail"]
            .as_str()
            .unwrap()
            .ends_with(&format!("Reference: {reference}.")));
    })
    .await;
}
