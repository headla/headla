//! Indexes through the API (issue #222): the `is_indexed` option of a field (made, shown, changed, refused where it cannot be), an index
//! on several fields (`/indexes/{collection}`: previewed, made, refused twice, dropped), who may do it, and what the model export holds.

mod common;

use common::api::as_admin;
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn call(s: &Services, method: &str, uri: &str, token: &str, body: Value) -> common::Answer {
    send(s, method, uri, Some(token), body).await
}

#[tokio::test]
async fn a_field_is_indexed_when_it_is_made_and_changed_afterwards() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let body = json!({"field": "rank", "type": "integer", "schema": {"is_indexed": true}});
        let preview = call(
            &s,
            "POST",
            "/fields/articles?preview=true",
            &admin,
            body.clone(),
        )
        .await;
        assert_eq!(preview.status, 200, "{:?}", preview.body);
        let sql = preview.body["data"]["sql"].to_string();
        assert!(
            sql.contains("ADD COLUMN") && sql.contains("CREATE INDEX"),
            "{sql}"
        );
        let made = call(&s, "POST", "/fields/articles", &admin, body).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        assert_eq!(made.body["data"]["schema"]["is_indexed"], true);
        let off = json!({"schema": {"is_indexed": false}});
        let changed = call(&s, "PATCH", "/fields/articles/rank", &admin, off).await;
        assert_eq!(
            changed.body["data"]["schema"]["is_indexed"], false,
            "{:?}",
            changed.body
        );
        let on = json!({"schema": {"is_indexed": true}});
        let again = call(&s, "PATCH", "/fields/articles/rank", &admin, on).await;
        assert_eq!(again.body["data"]["schema"]["is_indexed"], true);
        let kept = call(
            &s,
            "PATCH",
            "/fields/articles/rank",
            &admin,
            json!({"hidden": true}),
        )
        .await;
        assert_eq!(
            kept.body["data"]["schema"]["is_indexed"], true,
            "a patch that does not name it leaves it"
        );
    })
    .await;
}

#[tokio::test]
async fn an_index_that_cannot_be_made_is_a_400_that_names_the_field() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let long = json!({"field": "notes", "type": "text", "schema": {"is_indexed": true}});
        let refused = call(&s, "POST", "/fields/articles", &admin, long).await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
        assert_eq!(refused.body["errors"][0]["field"], "index", "{:?}", refused.body);
        let unique = json!({"field": "code", "type": "string", "schema": {"is_unique": true, "is_indexed": true}});
        assert_eq!(call(&s, "POST", "/fields/articles", &admin, unique).await.status, 400);
        let one = call(&s, "POST", "/indexes/articles", &admin, json!({"fields": ["title"]})).await;
        assert_eq!((one.status, one.body["errors"][0]["field"].clone()), (400, json!("fields")));
        for bad in [json!({}), json!({"fields": "title"}), json!({"fields": ["title", 4]}), json!({"fields": ["title", "nope"]})] {
            let a = call(&s, "POST", "/indexes/articles", &admin, bad.clone()).await;
            assert_eq!(a.status, 400, "{bad}: {:?}", a.body);
        }
        let missing = call(&s, "POST", "/indexes/nothing", &admin, json!({"fields": ["a", "b"]})).await;
        assert_eq!(missing.status, 403, "a collection that is not there looks like one the caller may not see");
    })
    .await;
}

#[tokio::test]
async fn an_index_on_several_fields_is_previewed_made_listed_and_exported() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let body = json!({"fields": ["status", "title"]});
        let preview = call(
            &s,
            "POST",
            "/indexes/articles?preview=true",
            &admin,
            body.clone(),
        )
        .await;
        assert_eq!(preview.status, 200, "{:?}", preview.body);
        assert!(preview.body["data"]["sql"][0]
            .as_str()
            .is_some_and(|q| q.starts_with("CREATE INDEX")));
        let none = call(&s, "GET", "/indexes/articles", &admin, Value::Null).await;
        assert_eq!(none.body["data"], json!([]), "a preview makes nothing");
        let made = call(&s, "POST", "/indexes/articles", &admin, body.clone()).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let name = made.body["data"]["name"].as_str().unwrap_or("").to_string();
        assert!(name.starts_with("articles_status_title_"), "{name}");
        let listed = call(&s, "GET", "/indexes/articles", &admin, Value::Null).await;
        assert_eq!(listed.body["data"][0]["fields"], json!(["status", "title"]));
        let shown = call(&s, "GET", "/collections/articles", &admin, Value::Null).await;
        assert_eq!(
            shown.body["data"]["indexes"][0]["name"],
            name.as_str(),
            "{:?}",
            shown.body
        );
        let export = call(&s, "GET", "/model/export", &admin, Value::Null).await;
        assert_eq!(
            export.body["data"]["indexes"][0]["collection"], "articles",
            "{:?}",
            export.body
        );
    })
    .await;
}

#[tokio::test]
async fn the_same_fields_twice_are_a_409_and_an_index_is_dropped_by_name() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let body = json!({"fields": ["status", "title"]});
        let made = call(&s, "POST", "/indexes/articles", &admin, body.clone()).await;
        let name = made.body["data"]["name"].as_str().unwrap_or("").to_string();
        let twice = call(&s, "POST", "/indexes/articles", &admin, body).await;
        assert_eq!(twice.status, 409, "{:?}", twice.body);
        let gone = call(
            &s,
            "DELETE",
            &format!("/indexes/articles/{name}"),
            &admin,
            Value::Null,
        )
        .await;
        assert_eq!(gone.status, 204);
        let again = call(
            &s,
            "DELETE",
            &format!("/indexes/articles/{name}"),
            &admin,
            Value::Null,
        )
        .await;
        assert_eq!(again.status, 403, "an index that is not there");
        let empty = call(&s, "GET", "/indexes/articles", &admin, Value::Null).await;
        assert_eq!(empty.body["data"], json!([]));
    })
    .await;
}

#[tokio::test]
async fn nobody_without_the_schema_privileges_reads_makes_or_drops_an_index() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let body = json!({"fields": ["status", "title"]});
        for (method, uri) in [
            ("GET", "/indexes/articles"),
            ("POST", "/indexes/articles"),
            ("POST", "/indexes/articles?preview=true"),
            ("DELETE", "/indexes/articles/anything"),
        ] {
            let a = call(&s, method, uri, &editor, body.clone()).await;
            assert_eq!(a.status, 403, "{method} {uri}: {:?}", a.body);
        }
        let anon = send(&s, "POST", "/indexes/articles", None, body).await;
        assert_eq!(anon.status, 403);
    })
    .await;
}

#[tokio::test]
async fn the_body_the_admin_sends_for_an_indexed_field_is_previewed_and_made() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let body = json!({"field": "rank", "type": "integer",
            "meta": {"required": false, "hidden": false, "readonly": false, "help_text": "", "label": "",
                     "options": {"choices": []}, "control": null, "control_options": {}, "format": null, "format_options": {}},
            "schema": {"default_value": null, "is_unique": false, "is_indexed": true}});
        let preview = call(&s, "POST", "/fields/articles?preview=true", &admin, body.clone()).await;
        assert_eq!(preview.status, 200, "{:?}", preview.body);
        let sql = preview.body["data"]["sql"].as_array().map_or(0, Vec::len);
        assert_eq!(sql, 2, "the column and its index: {:?}", preview.body);
        assert_eq!(call(&s, "POST", "/fields/articles", &admin, body).await.status, 200);
    })
    .await;
}
