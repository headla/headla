//! The data model editor through the API (issue #4): a small blog schema (posts, tags, comments) built with collections,
//! fields and relations of every kind, the SQL preview that writes nothing, the order of fields, relations that are
//! refused changing nothing, and every change in the activity log.

mod common;

use common::api::{ok, sql_of, texts};
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

fn names(list: &Value) -> Vec<String> {
    texts(list, |f| f["field"].as_str())
}

async fn collection(s: &Services, token: &str, name: &str, field: &str) {
    let body = json!({"collection": name, "fields": [{"field": field, "type": "string"}]});
    ok(s, "POST", "/collections", token, body).await;
}

/// The many-to-many: previewed (nothing is made), then made with its junction collection.
async fn many_to_many(s: &Services, admin: &str) {
    let body = json!({"kind": "m2m", "collection": "posts", "related": "tags"});
    let preview = ok(s, "POST", "/relations?preview=true", admin, body.clone()).await;
    let sql = sql_of(&preview);
    assert!(sql[0].starts_with("CREATE TABLE \"posts_tags\""), "{sql:?}");
    let none = send(s, "GET", "/fields/posts_tags", Some(admin), Value::Null).await;
    assert_eq!(none.status, 403, "a preview made nothing");
    let made = ok(s, "POST", "/relations", admin, body).await;
    assert_eq!(made, json!({"kind": "m2m", "collections": ["posts_tags"]}));
    let links = ok(s, "GET", "/fields/posts_tags", admin, Value::Null).await;
    assert_eq!(names(&links), ["id", "posts_id", "tags_id", "link_order"]);
    assert_eq!(links[1]["schema"]["foreign_key_table"], "posts");
    assert_eq!(links[2]["schema"]["foreign_key_table"], "tags");
    // The junction is a collection of its own with the default, a random UUID key, a hidden `link_order` that keeps the order of
    // its links, and links one pair once (issue #286).
    assert_eq!(links[3]["meta"]["hidden"], true);
    let junction = ok(s, "GET", "/collections/posts_tags", admin, Value::Null).await;
    assert_eq!(junction["meta"]["id_type"], "uuid4", "{junction:?}");
    let pair = &junction["indexes"][0];
    assert_eq!(
        (pair["fields"].clone(), pair["unique"].clone()),
        (json!(["posts_id", "tags_id"]), json!(true))
    );
    let posts = ok(s, "GET", "/collections/posts", admin, Value::Null).await;
    assert_eq!(
        posts["meta"]["id_type"], "uuid4",
        "a collection made without one gets the default, a random UUID"
    );
}

/// The one-to-many: a post has many comments, each holds the id of its post.
async fn one_to_many(s: &Services, admin: &str) {
    let body =
        json!({"kind": "o2m", "collection": "posts", "related": "comments", "field": "post"});
    let made = ok(s, "POST", "/relations", admin, body).await;
    assert_eq!(made["collections"], json!(["comments"]));
    let post = ok(s, "GET", "/fields/comments/post", admin, Value::Null).await;
    assert_eq!(post["schema"]["foreign_key_table"], "posts");
    let all = ok(s, "GET", "/relations", admin, Value::Null).await;
    let pairs: Vec<String> = all
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| {
                    format!(
                        "{}.{}",
                        r["collection"].as_str().unwrap_or(""),
                        r["field"].as_str().unwrap_or("")
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    for want in ["posts_tags.posts_id", "posts_tags.tags_id", "comments.post"] {
        assert!(pairs.contains(&want.to_string()), "{want} in {pairs:?}");
    }
}

#[tokio::test]
async fn a_blog_schema_is_built_through_the_api_with_a_junction_table() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        for (name, field) in [("posts", "title"), ("tags", "name"), ("comments", "text")] {
            collection(&s, &admin, name, field).await;
        }
        many_to_many(&s, &admin).await;
        one_to_many(&s, &admin).await;
        // The blog works: a post, a tag, a link, read back through the junction.
        let post = ok(
            &s,
            "POST",
            "/items/posts",
            &admin,
            json!({"title": "Hello"}),
        )
        .await["id"]
            .clone();
        let tag =
            ok(&s, "POST", "/items/tags", &admin, json!({"name": "news"})).await["id"].clone();
        let link = json!({"posts_id": post, "tags_id": tag});
        ok(&s, "POST", "/items/posts_tags", &admin, link).await;
        let uri = "/items/posts_tags?fields=posts_id.title,tags_id.name";
        let read = ok(&s, "GET", uri, &admin, Value::Null).await;
        assert_eq!(
            read,
            json!([{"posts_id": {"title": "Hello"}, "tags_id": {"name": "news"}}])
        );
    })
    .await;
}

#[tokio::test]
async fn previews_of_a_collection_and_a_field_write_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let body = json!({"collection": "notes", "fields": [{"field": "text", "type": "text"}]});
        let sql = sql_of(&ok(&s, "POST", "/collections?preview=true", &admin, body).await);
        assert!(
            sql[0].starts_with("CREATE TABLE \"notes\"") && sql[0].contains("\"text\" text"),
            "{sql:?}"
        );
        assert!(sql.iter().any(|q| q.contains("ENABLE ROW LEVEL SECURITY")));
        let gone = send(&s, "GET", "/collections/notes", Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 403);
        let body = json!({"field": "price", "type": "float"});
        let sql = sql_of(&ok(&s, "POST", "/fields/articles?preview=true", &admin, body).await);
        assert_eq!(
            sql,
            ["ALTER TABLE \"articles\" ADD COLUMN \"price\" numeric"]
        );
        let fields = ok(&s, "GET", "/fields/articles", &admin, Value::Null).await;
        assert!(!names(&fields).contains(&"price".to_string()));
        // What could not be applied cannot be previewed either.
        let same = json!({"field": "title", "type": "string"});
        let clash = send(
            &s,
            "POST",
            "/fields/articles?preview=true",
            Some(&admin),
            same,
        )
        .await;
        assert!(clash.status >= 400, "{:?}", clash.body);
    })
    .await;
}

#[tokio::test]
async fn a_relation_that_is_wrong_changes_nothing_and_only_schema_editors_may_make_one() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let wrong = [
            json!({"kind": "m2m", "collection": "articles", "related": "ghosts"}),
            json!({"kind": "m2m", "collection": "articles", "related": "articles"}),
            json!({"kind": "m2m", "collection": "articles", "related": "authors", "junction": "articles"}),
            json!({"kind": "o2m", "collection": "authors", "related": "articles"}),
            json!({"kind": "o2m", "collection": "authors", "related": "articles", "field": "title"}),
            json!({"kind": "sideways", "collection": "authors", "related": "articles", "field": "x"}),
            json!({"collection": "authors", "related": "articles", "field": "x"}),
        ];
        for body in wrong {
            let a = send(&s, "POST", "/relations", Some(&admin), body.clone()).await;
            assert!((400..500).contains(&a.status), "{body}: {} {:?}", a.status, a.body);
        }
        let collections = ok(&s, "GET", "/collections", &admin, Value::Null).await;
        let found: Vec<&str> = collections
            .as_array()
            .map(|a| a.iter().filter_map(|c| c["collection"].as_str()).collect())
            .unwrap_or_default();
        assert!(!found.iter().any(|c| c.contains("articles_")), "{found:?}");
        let body = json!({"kind": "m2m", "collection": "articles", "related": "authors"});
        for (who, token) in [("editor", Some(editor.as_str())), ("nobody", None)] {
            for uri in ["/relations", "/relations?preview=true"] {
                let a = send(&s, "POST", uri, token, body.clone()).await;
                assert!([401, 403].contains(&a.status), "{who} {uri}: {} {:?}", a.status, a.body);
            }
        }
    })
    .await;
}

/// The order of the fields: put in a new order, and refused when it does not name every field once.
async fn reorder(s: &Services, admin: &str, editor: &str) {
    collection(s, admin, "posts", "title").await;
    ok(
        s,
        "POST",
        "/fields/posts",
        admin,
        json!({"field": "body", "type": "text"}),
    )
    .await;
    let before = ok(s, "GET", "/fields/posts", admin, Value::Null).await;
    assert_eq!(names(&before), ["id", "title", "body"]);
    ok(
        s,
        "PUT",
        "/fields/posts",
        admin,
        json!({"fields": ["id", "body", "title"]}),
    )
    .await;
    let after = ok(s, "GET", "/fields/posts", admin, Value::Null).await;
    assert_eq!(names(&after), ["id", "body", "title"]);
    let bad = [
        json!({"fields": ["id", "body"]}),
        json!({"fields": ["id", "body", "title", "title"]}),
        json!({"fields": "x"}),
        json!({}),
    ];
    for body in bad {
        let a = send(s, "PUT", "/fields/posts", Some(admin), body.clone()).await;
        assert!((400..500).contains(&a.status), "{body}: {}", a.status);
    }
    let order = json!({"fields": ["id", "title", "body"]});
    let a = send(s, "PUT", "/fields/posts", Some(editor), order).await;
    assert_eq!(a.status, 403);
}

#[tokio::test]
async fn fields_are_reordered_and_every_schema_change_is_in_the_activity_log() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        reorder(&s, &admin, &editor).await;
        collection(&s, &admin, "tags", "name").await;
        let body = json!({"kind": "m2m", "collection": "posts", "related": "tags"});
        ok(&s, "POST", "/relations", &admin, body).await;
        let log = ok(&s, "GET", "/activity?limit=100", &admin, Value::Null).await;
        let seen = headla_testkit::http::activity_lines(&log);
        for want in [
            "create collections posts",
            "create fields posts.body",
            "update fields posts",
            "create relations posts_tags",
        ] {
            assert!(seen.contains(&want.to_string()), "{want} in {seen:?}");
        }
    })
    .await;
}
