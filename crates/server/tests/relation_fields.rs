//! One-to-many and many-to-many fields through the API (issue #217): a relation made with an alias gives the collection a
//! field with no column, `GET /items/posts?fields=title,tags.name` returns each post with its tags through the junction, and
//! an item is saved with its tags in one request.

mod common;

use common::api::{collections, ok};
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

#[path = "relation_fields/not_applicable.rs"]
mod not_applicable;

#[path = "relation_fields/new_relation.rs"]
mod new_relation;

async fn blog(s: &Services, admin: &str) {
    collections(
        s,
        admin,
        &[("posts", "title"), ("tags", "name"), ("comments", "text")],
    )
    .await;
    let tags = json!({"kind": "m2m", "collection": "posts", "related": "tags", "alias": "tags"});
    ok(s, "POST", "/relations", admin, tags).await;
    let comments = json!({"kind": "o2m", "collection": "posts", "related": "comments", "field": "post", "alias": "comments"});
    ok(s, "POST", "/relations", admin, comments).await;
}

#[tokio::test]
async fn posts_are_saved_with_their_tags_in_one_request_and_read_back_through_the_junction() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        blog(&s, &admin).await;
        let tags = ok(&s, "GET", "/fields/posts/tags", &admin, Value::Null).await;
        assert_eq!(tags["type"], "alias");
        assert_eq!(tags["meta"]["kind"], json!(["m2m"]));
        assert_eq!(tags["meta"]["control"], "tag-picker");
        assert_eq!(tags["meta"]["format"], "related-items");
        assert_eq!(tags["schema"]["foreign_key_table"], "tags");
        assert_eq!(tags["schema"]["junction_collection"], "posts_tags");
        let body = json!({"title": "Hello", "tags": [{"name": "news"}, {"name": "rust"}], "comments": [{"text": "first"}]});
        let id = ok(&s, "POST", "/items/posts", &admin, body).await["id"].clone();
        let uri = "/items/posts?fields=title,tags.name,comments.text";
        let read = ok(&s, "GET", uri, &admin, Value::Null).await;
        let names = json!([{"name": "news"}, {"name": "rust"}]);
        assert_eq!(read, json!([{"title": "Hello", "tags": names, "comments": [{"text": "first"}]}]));
        // Another request changes the set; keys read as plain names.
        let patch = json!({"tags": [2]});
        ok(&s, "PATCH", &format!("/items/posts/{id}"), &admin, patch).await;
        let keys = ok(&s, "GET", &format!("/items/posts/{id}?fields=tags"), &admin, Value::Null).await;
        assert_eq!(keys, json!({"tags": [2]}));
        // The relations list keeps to the fields that hold a link; the fields that read the other side are in /fields.
        let relations = ok(&s, "GET", "/relations", &admin, Value::Null).await;
        let fields: Vec<&str> = relations.as_array().into_iter().flatten().filter_map(|r| r["field"].as_str()).collect();
        assert!(!fields.contains(&"tags") && fields.contains(&"tags_id"), "{fields:?}");
    })
    .await;
}

#[tokio::test]
async fn a_save_that_is_refused_changes_nothing_and_bad_values_say_what_is_wrong() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        blog(&s, &admin).await;
        for (body, status) in [
            (
                json!({"title": "A", "tags": [{"name": "made first"}], "comments": [{"nope": 1}]}),
                400,
            ),
            (json!({"title": "B", "tags": 7}), 400),
            (json!({"title": "C", "tags": [99999]}), 400),
            (json!({"title": "D", "tags": {"drop": [1]}}), 400),
        ] {
            let a = send(&s, "POST", "/items/posts", Some(&admin), body.clone()).await;
            assert_eq!(a.status, status, "{body}: {:?}", a.body);
        }
        let posts = ok(&s, "GET", "/items/posts?fields=id", &admin, Value::Null).await;
        let tags = ok(&s, "GET", "/items/tags?fields=id", &admin, Value::Null).await;
        assert_eq!((posts, tags), (json!([]), json!([])), "nothing was made");
        refused_by_a_row_policy_with_or_without_nested_items(&s, &admin).await;
        // An alias cannot be made on its own: it needs its relation.
        let alone =
            json!({"field": "more", "type": "o2m", "schema": {"foreign_key_table": "tags"}});
        let a = send(&s, "POST", "/fields/posts", Some(&admin), alone).await;
        assert_eq!(a.status, 400, "{:?}", a.body);
        points_at_users(&s, &admin).await;
        // A filter or a sort on it is a refusal that says so.
        for uri in ["/items/posts?sort=tags", "/items/posts?filter[tags][_eq]=1"] {
            let a = send(&s, "GET", uri, Some(&admin), Value::Null).await;
            assert_eq!(a.status, 400, "{uri}: {:?}", a.body);
        }
    })
    .await;
}

/// A save that a row policy refuses is told the same reason whether it carries nested items or not (issue #734): the nested save went
/// through the batch, which answered 404 for an item the editor reads. Nothing of the nested save is kept.
async fn refused_by_a_row_policy_with_or_without_nested_items(s: &Services, admin: &str) {
    use headla_testkit::EDITOR_PW;
    for (collection, privilege) in [
        ("posts", "select"),
        ("posts", "update"),
        ("comments", "select"),
        ("comments", "insert"),
    ] {
        let grant = json!({"role": "editor", "collection": collection, "privilege": privilege, "effect": "allow"});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let open = json!({"role": "editor", "collection": "posts", "privilege": "update", "name": "open posts only",
        "using": {"title": {"_eq": "Open"}}});
    ok(s, "POST", "/policies", admin, open).await;
    let id = ok(s, "POST", "/items/posts", admin, json!({"title": "Closed"})).await["id"].clone();
    let editor = access_token(s, "editor@example.com", EDITOR_PW).await;
    let uri = format!("/items/posts/{id}");
    let plain = send(s, "PATCH", &uri, Some(&editor), json!({"title": "Taken"})).await;
    let with_comment = json!({"title": "Taken", "comments": [{"text": "sneaked in"}]});
    let nested = send(s, "PATCH", &uri, Some(&editor), with_comment).await;
    let reason = json!("Not allowed by the row policies of your role: \"open posts only\".");
    let detail = |a: &common::Answer| (a.status, a.body["detail"].clone());
    assert_eq!(detail(&plain), (403, reason.clone()), "{}", plain.body);
    assert_eq!(detail(&nested), (403, reason), "{}", nested.body);
    let comments = ok(s, "GET", "/items/comments?fields=id", admin, Value::Null).await;
    let title = ok(s, "GET", &format!("{uri}?fields=title"), admin, Value::Null).await;
    assert_eq!(
        (comments, title),
        (json!([]), json!({"title": "Closed"})),
        "nothing was kept"
    );
}

/// A uuid that points at the users (issue #393 review) is drawn with the user picker and only a person's id is saved in it. A uuid that
/// names another collection is refused with 400 (issue #516).
async fn points_at_users(s: &Services, admin: &str) {
    let owner = json!({"field": "owner", "type": "uuid", "schema": {"foreign_key_table": "users"}});
    let made = ok(s, "POST", "/fields/posts", admin, owner).await;
    let shown = (&made["meta"]["control"], &made["meta"]["format"]);
    assert_eq!(shown, (&json!("user"), &json!("user-name")));
    assert_eq!(made["schema"]["foreign_key_table"], "users");
    let nobody = json!({"title": "E", "owner": "0190c5a0-0000-7000-8000-000000000000"});
    let a = send(s, "POST", "/items/posts", Some(admin), nobody).await;
    assert_eq!(a.status, 400, "{:?}", a.body);
    let me = ok(s, "GET", "/users/me", admin, Value::Null).await;
    ok(
        s,
        "POST",
        "/items/posts",
        admin,
        json!({"title": "F", "owner": me["id"]}),
    )
    .await;
    a_deleted_person_leaves_the_field_empty(s, admin).await;
    no_other_field_points_anywhere(s, admin).await;
    not_applicable::relation_properties_on_a_plain_field_are_refused(s, admin).await;
    new_relation::new_relations_keep_or_refuse_every_property(s, admin).await;
}

/// A uuid that names a collection other than the users, or a field that is neither a relation nor a uuid naming any collection
/// (issue #516), is refused and nothing is made: the name is not dropped silently.
async fn no_other_field_points_anywhere(s: &Services, admin: &str) {
    for body in [
        json!({"field": "writer", "type": "uuid", "schema": {"foreign_key_table": "tags"}}),
        json!({"field": "writer", "type": "uuid", "related_collection": "userz"}),
        json!({"field": "writer", "type": "string", "schema": {"foreign_key_table": "tags"}}),
        // An empty schema name does not hide the related collection the body gives beside it.
        json!({"field": "writer", "type": "string", "schema": {"foreign_key_table": null}, "related_collection": "tags"}),
        // Only a uuid points at the users; an integer naming a collection is the short form of a relation, so a boolean is used here.
        json!({"field": "writer", "type": "boolean", "schema": {"foreign_key_table": "users"}}),
    ] {
        let a = send(s, "POST", "/fields/posts", Some(admin), body.clone()).await;
        assert_eq!(a.status, 400, "{body}: {:?}", a.body);
        assert_eq!(
            a.body["code"], "INVALID_BODY",
            "the public code of an invalid payload"
        );
        let words = a.body["detail"].as_str().unwrap_or_default();
        assert!(
            words.contains("Only a relation points at a collection"),
            "{words}"
        );
    }
    let fields = ok(s, "GET", "/fields/posts", admin, Value::Null).await;
    let made = fields.as_array().into_iter().flatten();
    assert!(made.clone().all(|f| f["field"] != "writer"), "{fields}");
}

/// Deleting a person empties the fields that held them.
async fn a_deleted_person_leaves_the_field_empty(s: &Services, admin: &str) {
    let gone =
        json!({"email": "gone@example.com", "password": "a long and unusual passphrase 7391"});
    let gone = ok(s, "POST", "/users", admin, gone).await["id"].clone();
    let body = json!({"title": "G", "owner": gone});
    let post = ok(s, "POST", "/items/posts", admin, body).await["id"].clone();
    let uri = format!("/users/{}", gone.as_str().unwrap_or_default());
    ok(s, "DELETE", &uri, admin, Value::Null).await;
    let uri = format!("/items/posts/{post}?fields=owner");
    assert_eq!(
        ok(s, "GET", &uri, admin, Value::Null).await,
        json!({"owner": null})
    );
}
