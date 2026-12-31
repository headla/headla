//! A query may not reach, through a relation, a column the caller cannot read (issue #302), checked against the real database and the
//! demo's grants: the anonymous role reads published articles and the authors' names, not their emails. The answer is the 400 of a column
//! that does not exist (issue #1377; `hidden_columns.rs` compares the two).
//!
//! The closest test is the self-test step `access` (`crates/check/src/steps/access/columns.rs`), which refuses a filter on a hidden column of
//! the collection itself. This test covers the same case over the in-process server with the exact statuses, one request at a time.
//! The model routes (`/fields`, `/collections`, `/relations`) follow the same grants (issue #577), extended here as they hide the same
//! demo column and need the same server.

mod common;

use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn status(s: &Services, token: Option<&str>, uri: &str) -> u16 {
    send(s, "GET", uri, token, Value::Null).await.status
}

#[tokio::test]
async fn a_hidden_column_of_a_related_collection_cannot_be_filtered_sorted_or_aggregated() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let anon = |uri: &'static str| {
            let s = s.clone();
            async move { status(&s, None, uri).await }
        };
        // The collection itself: the answer that the others have to match.
        assert_eq!(
            anon("/items/authors?filter[email][_eq]=mara@example.com").await,
            400
        );
        for hidden in [
            "/items/articles?filter[author][email][_eq]=mara@example.com",
            "/items/articles?filter=%7B%22_or%22:[%7B%22author%22:%7B%22email%22:%7B%22_eq%22:%22x%22%7D%7D%7D]%7D",
            "/items/articles?sort=author.email",
            "/items/articles?sort=-author.email",
            "/items/articles?aggregate[max]=author.email",
            "/items/articles?aggregate[countDistinct]=author.email",
        ] {
            assert_eq!(anon(hidden).await, 400, "{hidden}");
        }
        // What the role may read still works through the relation.
        let by_name = "/items/articles?filter[author][name][_contains]=a";
        assert_eq!(anon(by_name).await, 200);
        // `fields` and `search` never showed the column: nothing is found by it and nothing is returned of it.
        let found = send(
            &s,
            "GET",
            "/items/articles?search=mara@example.com",
            None,
            Value::Null,
        )
        .await;
        assert_eq!(found.status, 200);
        assert_eq!(found.body["data"].as_array().map(Vec::len), Some(0));
        let deep = send(
            &s,
            "GET",
            "/items/articles?fields=title,author.*",
            None,
            Value::Null,
        )
        .await;
        let authors: Vec<&Value> = deep.body["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| &a["author"])
            .collect();
        assert!(
            !authors.is_empty() && authors.iter().all(|a| a.get("email").is_none()),
            "{authors:?}"
        );
        // A caller who may read the column is not refused.
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let by_email = "/items/articles?filter[author][email][_eq]=mara@example.com";
        assert_eq!(status(&s, Some(&admin), by_email).await, 200);
    })
    .await;
}

/// The names of the fields in a list of `/fields`, as `collection.field`.
fn field_names(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            format!(
                "{}.{}",
                f["collection"].as_str().unwrap_or(""),
                f["field"].as_str().unwrap_or("")
            )
        })
        .collect()
}

/// Issue #577: the model routes show the anonymous caller no column it may not read. The demo hides `authors.email`.
#[tokio::test]
async fn the_model_routes_leave_out_a_column_the_caller_may_not_use() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let get = |uri: &'static str| {
            let s = s.clone();
            async move { send(&s, "GET", uri, None, Value::Null).await.body["data"].clone() }
        };
        let all = field_names(&get("/fields").await);
        assert!(all.contains(&"authors.name".to_string()), "{all:?}");
        assert!(!all.contains(&"authors.email".to_string()), "{all:?}");
        let authors = field_names(&get("/fields/authors").await);
        assert!(
            !authors.is_empty() && !authors.contains(&"authors.email".to_string()),
            "{authors:?}"
        );
        let one = send(&s, "GET", "/fields/authors/email", None, Value::Null).await;
        assert_eq!(one.status, 403, "a hidden field answers like a missing one");
        // The read flags of a column the public may read.
        let name = get("/fields/authors/name").await;
        assert_eq!(
            (name["can_read"].clone(), name["can_update"].clone()),
            (true.into(), false.into())
        );
    })
    .await;
}

/// A role that may create and update `articles.secret_note` but not read it, reads the text of the comments but not the author they
/// belong to, and may do nothing with `articles.body` or `articles.author`. It may add to and change the model, not read it. Returns its
/// token.
async fn note_writer(s: &Services, admin: &str) -> String {
    let made = send(
        s,
        "POST",
        "/roles",
        Some(admin),
        json!({"name": "Note writers"}),
    )
    .await;
    let role = made.body["data"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    for (coll, privilege, columns) in [
        ("articles", "select", json!(["title"])),
        ("articles", "insert", json!(["title", "secret_note"])),
        ("articles", "update", json!(["secret_note"])),
        ("authors", "select", json!(["name", "comments"])),
        ("comments", "select", json!(["text"])),
        ("headla:schema", "insert", Value::Null),
        ("headla:schema", "update", Value::Null),
    ] {
        let grant =
            json!({"role": role, "collection": coll, "privilege": privilege, "columns": columns});
        let r = send(s, "POST", "/permissions", Some(admin), grant).await;
        assert!(r.status < 300, "{coll} {privilege}: {}", r.body);
    }
    let (email, pw) = ("notes@example.com", "a writer of notes 6614");
    let new = json!({"email": email, "password": pw, "roles": [role]});
    let r = send(s, "POST", "/users", Some(admin), new).await;
    assert_eq!(r.status, 200, "{}", r.body);
    common::token(s, email, pw).await
}

/// The model the note writer needs: `articles.secret_note`, the comments of an author (`comments.author_ref`, `authors.comments`), and
/// `articles.body` as the title field of the articles.
async fn note_model(s: &Services, admin: &str) {
    for (method, uri, body) in [
        (
            "POST",
            "/fields/articles",
            json!({"field": "secret_note", "type": "string"}),
        ),
        (
            "POST",
            "/collections",
            json!({"collection": "comments", "fields": [{"field": "text", "type": "string"}]}),
        ),
        (
            "POST",
            "/relations",
            json!({"kind": "o2m", "collection": "authors", "related": "comments", "field": "author_ref", "alias": "comments"}),
        ),
        (
            "PATCH",
            "/collections/articles",
            json!({"meta": {"title_field": "body"}}),
        ),
    ] {
        let r = send(s, method, uri, Some(admin), body).await;
        assert!(r.status < 300, "{method} {uri}: {}", r.body);
    }
}

/// The server with the note writer's model: the services, the administrator's token and the writer's.
async fn note_world(env: &headla_testkit::Env) -> (Services, String, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    note_model(&s, &admin).await;
    // A signed-in caller also holds the public role's read grants (#576), and the demo's public role reads every column of the
    // articles: without that grant the writer's own column lists are all it holds on them.
    let list = send(&s, "GET", "/permissions", Some(&admin), Value::Null)
        .await
        .body;
    let public = list["data"].as_array().into_iter().flatten().find(|g| {
        (&g["role"], &g["collection"], &g["privilege"])
            == (
                &json!(headla_core::ANON_ROLE),
                &json!("articles"),
                &json!("select"),
            )
    });
    let uri = format!(
        "/permissions/{}",
        public.map(|g| g["id"].clone()).unwrap_or_default()
    );
    assert_eq!(
        send(&s, "DELETE", &uri, Some(&admin), Value::Null)
            .await
            .status,
        204,
        "{uri}"
    );
    let writer = note_writer(&s, &admin).await;
    (s, admin, writer)
}

/// Issue #577: a field is shown when any grant (read, create, update) covers its column, with flags; one with none is absent from
/// `/fields`, `/collections` and `/relations`; a shown link names no hidden column. The administrator is the positive control.
#[tokio::test]
async fn a_field_the_caller_may_only_write_is_shown_with_its_flags_and_names_nothing_hidden() {
    with_env(true, |env| async move {
        let (s, admin, writer) = note_world(&env).await;
        let get = |who: &str, uri: &str| {
            let (s, who, uri) = (s.clone(), who.to_string(), uri.to_string());
            async move { send(&s, "GET", &uri, Some(&who), Value::Null).await.body["data"].clone() }
        };
        let note = get(&writer, "/fields/articles/secret_note").await;
        let flags = |f: &Value| (f["can_read"].clone(), f["can_create"].clone(), f["can_update"].clone());
        assert_eq!(flags(&note), (false.into(), true.into(), true.into()), "{note}");
        let fields = field_names(&get(&writer, "/fields/articles").await);
        assert_eq!(fields, ["articles.id", "articles.title", "articles.secret_note"]);
        assert!(!field_names(&get(&writer, "/fields").await).contains(&"articles.body".to_string()));
        assert!(field_names(&get(&admin, "/fields").await).contains(&"articles.body".to_string()));
        // The title field is the hidden `body`: the collection answer does not name it.
        assert_eq!(get(&writer, "/collections/articles").await["meta"]["title_field"], Value::Null);
        assert_eq!(get(&admin, "/collections/articles").await["meta"]["title_field"], "body");
        // `articles.author` and `comments.author_ref` are links the writer may not use: no relation names them.
        let links = |list: Value| field_names(&list);
        let theirs = links(get(&writer, "/relations").await);
        assert!(!theirs.iter().any(|l| l == "articles.author" || l == "comments.author_ref"), "{theirs:?}");
        let all = links(get(&admin, "/relations").await);
        assert!(all.contains(&"comments.author_ref".to_string()), "{all:?}");
        // The one-to-many is shown, its hidden back-reference is not named; the administrator gets the real one.
        let back = |f: Value| f["schema"]["related_field"].clone();
        assert_eq!(back(get(&writer, "/fields/authors/comments").await), Value::Null);
        assert_eq!(back(get(&admin, "/fields/authors/comments").await), "author_ref");
    })
    .await;
}

// The closest test is `a_field_the_caller_may_only_write_is_shown_with_its_flags_and_names_nothing_hidden` above, which sets up the
// same writer; it cannot be extended, because it reads the model, and this changes it (review of #577), and it would pass 50 lines.
/// A change of the model that went through is answered with what was written, also for a caller who may not read the model and whose
/// column lists do not cover the new column. On main these routes answered with the collection or field; they must not become 403.
/// A later change or rename of that hidden column goes through too, but its answer does not show the column (review of #743).
#[tokio::test]
async fn whoever_may_change_the_model_without_reading_it_gets_what_they_wrote() {
    with_env(true, |env| async move {
        let (s, _, writer) = note_world(&env).await;
        // Each change: method, address, body, a part of its answer and its value. No column list covers `summary`: rights all off.
        let changes = json!([
            ["POST", "/collections", {"collection": "drafts", "fields": [{"field": "text", "type": "string"}]}, "/collection", "drafts"],
            ["PATCH", "/collections/drafts", {"meta": {"icon": "pen"}}, "/meta/icon", "pen"],
            // No grant covers a column of `drafts`: the new order goes through and shows no field (review of #743).
            ["PUT", "/fields/drafts", {"fields": ["text", "id"]}, "", []],
            ["POST", "/fields/articles", {"field": "summary", "type": "string"}, "/can_read", false],
            // `summary` is hidden from the writer: a change or rename of it goes through, and the answer leaves it out (review of #743).
            ["PATCH", "/fields/articles/summary", {"meta": {"help_text": "Short"}}, "", null],
            ["POST", "/fields/articles/summary/rename", {"to": "abstract"}, "/made", null],
            ["POST", "/collections/drafts/rename", {"to": "sketches"}, "/made/collection", "sketches"]
        ]);
        for c in changes.as_array().into_iter().flatten() {
            let (method, uri) = (c[0].as_str().unwrap_or(""), c[1].as_str().unwrap_or(""));
            let r = send(&s, method, uri, Some(&writer), c[2].clone()).await;
            // A change of a field the writer may not see answers 204 with no body; every other change 200.
            let status = if method == "PATCH" && c[3] == "" { 204 } else { 200 };
            assert_eq!(r.status, status, "{method} {uri}: {}", r.body);
            let part = r.body["data"].pointer(c[3].as_str().unwrap_or("")).cloned();
            assert_eq!(part.unwrap_or(Value::Null), c[4], "{method} {uri}: {}", r.body);
        }
    })
    .await;
}
