//! Renaming through the API (issue #2): the answer says what a rename touches before it is made, a rename changes the table and
//! everything that names it, the old key keeps working with `Deprecation` and `Sunset` until it ends, and a refused rename changes
//! nothing.

mod common;

use common::{access_token, send, Answer, Services};
use headla_core::model::valid_identifier;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;
use utoipa::OpenApi;

async fn admin_send(s: &Services, token: &str, (method, uri): (&str, &str), body: Value) -> Answer {
    send(s, method, uri, Some(token), body).await
}

fn titles(a: &Answer, key: &str) -> Vec<String> {
    a.body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i[key].as_str())
        .map(String::from)
        .collect()
}

#[tokio::test]
async fn a_preview_changes_nothing_and_says_what_follows() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let a = admin_send(
            &s,
            &admin,
            ("POST", "/fields/articles/status/rename?preview=true"),
            json!({"to": "state"}),
        )
        .await;
        assert_eq!(a.status, 200, "{:?}", a.body);
        let policies = a.body["data"]["impact"]["row_policies"]
            .as_array()
            .map(Vec::len);
        assert!(
            policies >= Some(1),
            "the policies that name status are listed: {:?}",
            a.body
        );
        assert!(a.body["data"]["made"].is_null());
        let still = admin_send(&s, &admin, ("GET", "/fields/articles/status"), Value::Null).await;
        assert_eq!(still.status, 200, "nothing was renamed");
    })
    .await;
}

#[tokio::test]
async fn the_old_key_answers_with_deprecation_until_it_ends() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let field = admin_send(&s, &admin, ("POST", "/fields/articles/title/rename"), json!({"to": "headline", "alias_days": 30})).await;
        assert_eq!(field.status, 200, "{:?}", field.body);
        assert_eq!(field.body["data"]["made"]["field"], "headline");
        let coll = admin_send(&s, &admin, ("POST", "/collections/articles/rename"), json!({"to": "posts", "alias_days": 7})).await;
        assert_eq!(coll.status, 200, "{:?}", coll.body);
        let now = admin_send(&s, &admin, ("GET", "/items/posts?fields=headline&sort=headline"), Value::Null).await;
        assert_eq!(now.status, 200);
        assert!(now.header("deprecation").is_empty(), "the new keys carry no notice");
        // The old collection and the old field keys read, filter, sort and write as before; the answer uses the new keys.
        let old = admin_send(&s, &admin, ("GET", "/items/articles?fields=title&sort=-title&filter[title][_not_null]=true"), Value::Null).await;
        assert_eq!(old.status, 200, "{:?}", old.body);
        // RFC 9745: `@<unix time>` of the rename, the same form the deprecated routes send, never `true`.
        let since: i64 = old.first("deprecation").strip_prefix('@').and_then(|n| n.parse().ok()).unwrap_or(0);
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        assert!((clock - 300..=clock + 5).contains(&since), "{:?}", old.headers);
        assert!(old.first("sunset").ends_with("GMT"), "{:?}", old.headers);
        assert_eq!(titles(&old, "headline").len(), titles(&now, "headline").len());
        let json_filter = "/items/articles?fields=title&filter=%7B%22title%22%3A%7B%22_contains%22%3A%22a%22%7D%7D";
        assert_eq!(admin_send(&s, &admin, ("GET", json_filter), Value::Null).await.status, 200);
        let body = json!({"status": "draft", "title": "Written by the old key", "slug": "old-key", "author": 1});
        let made = admin_send(&s, &admin, ("POST", "/items/articles"), body).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        assert_eq!(made.body["data"]["headline"], "Written by the old key");
        // A caller without the permission gets what the new key gives it, and the notice does not tell it anything more.
        let nobody = send(&s, "GET", "/items/articles", None, Value::Null).await;
        assert_eq!(nobody.status, 200, "the anonymous reader of published articles still reads them");
        let unknown = send(&s, "GET", "/items/nothing", None, Value::Null).await;
        assert_eq!((unknown.status, unknown.header("deprecation").len()), (403, 0));
        // The period ends: the old keys are plain unknown keys again.
        sqlx::query("UPDATE headla_aliases SET expires_at = now() - interval '1 second'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let gone = admin_send(&s, &admin, ("GET", "/items/articles"), Value::Null).await;
        assert_eq!((gone.status, gone.header("deprecation").len()), (403, 0), "{:?}", gone.body);
        let field_gone = admin_send(&s, &admin, ("GET", "/items/posts?fields=title,headline"), Value::Null).await;
        let item = &field_gone.body["data"][0];
        assert!(item.get("title").is_none() && item.get("headline").is_some(), "{item}");
        assert!(field_gone.header("deprecation").is_empty());
    })
    .await;
}

/// Renames that are refused: (who is asking, what is renamed, the body, the status).
fn refused<'a>(admin: &'a str, author: &'a str) -> Vec<(&'a str, &'static str, Value, u16)> {
    let (slug, articles) = (
        "/fields/articles/slug/rename",
        "/collections/articles/rename",
    );
    vec![
        (admin, slug, json!({"to": "title"}), 409),
        (admin, slug, json!({"to": "Slug"}), 400),
        (admin, slug, json!({"to": "x", "alias_days": 400}), 400),
        (admin, slug, json!({}), 400),
        (
            admin,
            "/fields/articles/id/rename",
            json!({"to": "key"}),
            400,
        ),
        (admin, articles, json!({"to": "authors"}), 409),
        (admin, articles, json!({"to": "users"}), 409),
        (
            admin,
            "/collections/nothing/rename",
            json!({"to": "posts"}),
            403,
        ),
        (author, articles, json!({"to": "posts"}), 403),
        (author, slug, json!({"to": "web_slug"}), 403),
    ]
}

#[tokio::test]
async fn a_refused_rename_changes_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        let snapshot = ("GET", "/model/export");
        let before = admin_send(&s, &admin, snapshot, Value::Null).await.body;
        for (token, uri, body, status) in refused(&admin, &author) {
            let a = admin_send(&s, token, ("POST", uri), body.clone()).await;
            assert_eq!(a.status, status, "{uri} {body}: {:?}", a.body);
        }
        let to = json!({"to": "posts"});
        let none = send(&s, "POST", "/collections/articles/rename", None, to).await;
        assert_eq!(
            none.status, 403,
            "the anonymous role has no schema permission"
        );
        assert_eq!(
            admin_send(&s, &admin, snapshot, Value::Null).await.body,
            before
        );
    })
    .await;
}

#[tokio::test]
async fn a_key_an_old_key_still_holds_is_not_free_and_can_be_taken_back() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // A key an old key still holds can not be taken by something else.
        let title = ("POST", "/fields/articles/title/rename");
        admin_send(
            &s,
            &admin,
            title,
            json!({"to": "headline", "alias_days": 30}),
        )
        .await;
        let slug = ("POST", "/fields/articles/slug/rename");
        let taken = admin_send(&s, &admin, slug, json!({"to": "title"})).await;
        assert_eq!(taken.status, 409, "{:?}", taken.body);
        let new_field = json!({"field": "title", "type": "string"});
        let again = admin_send(&s, &admin, ("POST", "/fields/articles"), new_field).await;
        assert_eq!(
            again.status, 409,
            "a new field can not take the old key either: {:?}",
            again.body
        );
        let coll = ("POST", "/collections/articles/rename");
        admin_send(&s, &admin, coll, json!({"to": "posts", "alias_days": 7})).await;
        let new_collection = json!({"collection": "articles", "fields": []});
        let held = admin_send(&s, &admin, ("POST", "/collections"), new_collection).await;
        assert_eq!(held.status, 409, "{:?}", held.body);
        // Taking the old key back is a rename like any other.
        let back = admin_send(
            &s,
            &admin,
            ("POST", "/collections/posts/rename"),
            json!({"to": "articles"}),
        )
        .await;
        assert_eq!(back.status, 200, "{:?}", back.body);
        let read = admin_send(
            &s,
            &admin,
            ("GET", "/items/articles?fields=headline"),
            Value::Null,
        )
        .await;
        assert_eq!(
            (read.status, read.header("deprecation").len()),
            (200, 0),
            "{:?}",
            read.body
        );
    })
    .await;
}

/// Issue #1242: the pattern the API document gives for a new key says the same as the rule the handlers check. PostgreSQL reads the pattern, so
/// a real regular expression engine decides, not a second copy of the rule.
// Closest test: `identifiers` in `crates/core/src/model/names.rs`, which checks the rule alone: that crate knows neither the document nor a
// database, and no other test of this file asks for names without renaming something.
#[tokio::test]
async fn the_documented_pattern_of_a_key_takes_the_names_the_rule_takes() {
    let doc = serde_json::to_value(headla_api::ApiDoc::openapi()).unwrap_or_default();
    let keys = [
        ("NewCollection", "collection"),
        ("FieldBody", "field"),
        ("RenameBody", "to"),
    ];
    let patterns =
        keys.map(|(shape, key)| &doc["components"]["schemas"][shape]["properties"][key]["pattern"]);
    let (longest, too_long) = ("a".repeat(63), "a".repeat(64));
    let names = [
        ("title", true),
        ("a", true),
        ("site_settings2", true),
        (longest.as_str(), true),
        (too_long.as_str(), false),
        ("Title", false),
        ("siteName", false),
        ("2fast", false),
        ("_title", false),
        ("a-b", false),
        ("caf\u{e9}", false),
        ("title\n", false),
        ("", false),
    ];
    with_env(false, |env| async move {
        for pattern in patterns {
            let pattern = pattern.as_str().expect("the key has a pattern");
            for (name, valid) in names {
                let (matches,): (bool,) = sqlx::query_as("SELECT $1::text ~ $2::text")
                    .bind(name)
                    .bind(pattern)
                    .fetch_one(&env.db.pool)
                    .await
                    .unwrap();
                assert_eq!(
                    (matches, valid_identifier(name)),
                    (valid, valid),
                    "{name:?}"
                );
            }
        }
    })
    .await;
}
