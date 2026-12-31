//! Headla's own names in the API (issue #226): the filter operators, the counts, the model export and the messages. The old
//! spellings are no longer part of the API and there is no alias for them; this file builds them from pieces so the whole tree can
//! be held to "none of them is written" (`crates/arch/tests/api_names.rs`).

mod common;

use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn titles(s: &Services, token: &str, query: &str) -> (u16, Vec<String>) {
    let uri = format!("/items/articles?fields=title&sort=id&{query}");
    let a = send(s, "GET", &uri, Some(token), Value::Null).await;
    let list = a.body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["title"].as_str())
        .map(String::from)
        .collect();
    (a.status, list)
}

#[tokio::test]
async fn the_operators_have_headlas_own_names_and_the_short_forms_answer_with_a_refusal() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        assert_eq!(titles(&s, &admin, "").await.1.len(), 6);
        for (query, want) in [
            ("filter[status][_not_in]=draft,archived", 3),
            ("filter[status][_in]=draft,archived", 3),
            ("filter[published_on][_is_null]=true", 2),
            ("filter[published_on][_not_null]=true", 4),
            ("filter[title][_contains_any_case]=GUIDE", 0),
            ("filter[title][_contains_any_case]=ROADMAP", 1),
            ("filter[title][_not_contains]=roadmap", 5),
            ("filter[title][_not_contains_any_case]=ROADMAP", 5),
            ("filter[slug][_starts_with_any_case]=GETTING", 1),
            ("filter[slug][_not_starts_with]=getting", 5),
            ("filter[slug][_ends_with_any_case]=ITEMS", 0),
            ("filter[slug][_not_ends_with]=sorting", 5),
            ("filter[status][_eq_any_case]=DRAFT", 2),
            ("filter[status][_neq_any_case]=DRAFT", 4),
            ("filter[title][_is_empty]=true", 0),
            ("filter[title][_not_empty]=true", 6),
            ("filter[views][_not_between]=1,2000", 3),
        ] {
            let (status, found) = titles(&s, &admin, query).await;
            assert_eq!((status, found.len()), (200, want), "{query}: {found:?}");
        }
        // The short forms are not operators: no alias, a 400.
        for (prefix, rest) in [
            ("n", "in"),
            ("", "null"),
            ("n", "null"),
            ("", "empty"),
            ("i", "contains"),
            ("n", "between"),
            ("i", "starts_with"),
        ] {
            let uri = format!("/items/articles?fields=title&filter[status][_{prefix}{rest}]=draft");
            let a = send(&s, "GET", &uri, Some(&admin), Value::Null).await;
            assert_eq!(a.status, 400, "{uri}: {:?}", a.body);
        }
    })
    .await;
}

#[tokio::test]
async fn counts_are_asked_for_with_count_and_reported_as_count() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let get = |query: &str| {
            let uri = format!("/items/articles?fields=id&limit=2&{query}");
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, "GET", &uri, Some(&admin), Value::Null).await }
        };
        let both = get("count=all,matching&filter[status][_eq]=draft").await;
        assert_eq!(
            both.body["count"],
            json!({"all": 6, "matching": 2}),
            "{:?}",
            both.body
        );
        assert_eq!(both.body["data"].as_array().map(Vec::len), Some(2));
        let star = get("count=*").await;
        assert_eq!(star.body["count"], json!({"all": 6, "matching": 6}));
        let one = get("count=matching&filter[status][_eq]=published").await;
        assert_eq!(one.body["count"], json!({"matching": 3}));
        let none = get("fields=id").await;
        assert!(
            none.body.get("count").is_none() && none.body.get("meta").is_none(),
            "{:?}",
            none.body
        );
        assert_eq!(get("count=total").await.status, 400);
        // Issue #525: the estimate is a number from the statistics, asked for by name and not by `*`.
        let estimate = get("count=estimate,matching&filter[status][_eq]=draft").await;
        assert!(
            estimate.body["count"]["estimate"].is_u64(),
            "{:?}",
            estimate.body
        );
        assert_eq!(estimate.body["count"]["matching"], 2);
        // The old parameter counts nothing.
        let old = get("meta=*").await;
        assert!(
            old.body.get("count").is_none() && old.body.get("meta").is_none(),
            "{:?}",
            old.body
        );
        // The jobs list reports its count the same way.
        let jobs = send(&s, "GET", "/jobs?limit=1", Some(&admin), Value::Null).await;
        assert!(jobs.body["count"]["matching"].is_u64(), "{:?}", jobs.body);
    })
    .await;
}

#[tokio::test]
async fn the_model_is_exported_from_model_export_and_the_old_path_is_not_there() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let a = send(&s, "GET", "/model/export", Some(&admin), Value::Null).await;
        assert_eq!(a.status, 200, "{:?}", a.body);
        assert_eq!(a.body["data"]["version"], 1);
        assert!(a.body["data"]["collections"]
            .as_array()
            .is_some_and(|c| c.len() >= 3));
        assert!(a.body["data"]["fields"]
            .as_array()
            .is_some_and(|f| f.len() > 10));
        let anon = send(&s, "GET", "/model/export", None, Value::Null).await;
        assert_eq!(anon.status, 403, "the export needs the schema permission");
        let old = format!("/{}/{}", "schema", "snapshot");
        let missing = send(&s, "GET", &old, Some(&admin), Value::Null).await;
        assert_eq!(missing.status, 404, "{:?}", missing.body);
        // The routes are named by the OpenAPI document; the root has no list of them (issue #1374).
        let doc = send(&s, "GET", "/server/openapi", None, Value::Null).await;
        let paths = &doc.body["paths"];
        assert!(paths["/model/export"].is_object() && paths[&old].is_null());
        let root = send(&s, "GET", "/", None, Value::Null).await;
        assert!(root.body["data"]["endpoints"].is_null(), "{:?}", root.body);
    })
    .await;
}

#[tokio::test]
async fn the_messages_use_headlas_words() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let anon = send(&s, "GET", "/model/export", None, Value::Null).await;
        assert_eq!(anon.body["detail"], "Your role can't do this.", "{:?}", anon.body);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let policy = json!({"role": "editor", "collection": "ghosts", "privilege": "select", "name": "x", "using": {}});
        let a = send(&s, "POST", "/policies", Some(&admin), policy).await;
        let detail = a.body["detail"].as_str().unwrap_or("");
        assert!(
            a.status >= 400 && detail.contains("There is no collection called \"ghosts\""),
            "{} {:?}",
            a.status,
            a.body
        );
    })
    .await;
}
