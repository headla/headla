//! One-to-many and many-to-many fields against real PostgreSQL (issue #217): posts with tags through a junction and with
//! comments that point back. An item is saved with its tags in one request and one transaction, the fields read through the
//! ordinary read with the caller's grants and row-level security, and a refusal anywhere in a save changes nothing.

mod collections_common;

use collections_common::blog;
use headla_core::{ApiError, Caller, Key, Query};
use headla_testkit::{with_env, Env, EDITOR_PW};
use serde_json::{json, Value};

fn query(fields: &str) -> Query {
    Query::parse(&[("fields".to_string(), fields.to_string())]).unwrap()
}

async fn count(env: &Env, coll: &str, sys: &Caller) -> usize {
    let (data, _) = env
        .services
        .items
        .list(coll, &Query::default(), sys)
        .await
        .unwrap();
    data.as_array().map_or(0, Vec::len)
}

async fn read(env: &Env, id: Key, fields: &str, who: &Caller) -> Value {
    env.services
        .items
        .get("posts", id, &query(fields), who)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_item_is_saved_with_its_tags_and_comments_and_read_back_through_them() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        let items = &env.services.items;
        let kept = items.create("tags", &json!({"name": "kept"}), &sys).await.unwrap();
        let body = json!({"title": "Hello", "tags": [kept, {"name": "news"}], "comments": [{"text": "first"}]});
        let id = items.create("posts", &body, &sys).await.unwrap();
        let got = read(&env, id, "title,tags.name,comments.text", &sys).await;
        assert_eq!(
            got,
            json!({"title": "Hello", "tags": [{"name": "news"}, {"name": "kept"}], "comments": [{"text": "first"}]})
        );
        // The fields are in the field list of the collection, with no column behind them.
        let posts = env.services.schema.model_view_of("posts", &sys).await.unwrap();
        let names: Vec<&str> = posts.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["id", "title", "tags", "comments"]);
        // A list names the whole set; the junction rows that are left out go.
        items.update("posts", id, &json!({"tags": [kept]}), &sys).await.unwrap();
        assert_eq!(read(&env, id, "tags", &sys).await, json!({"tags": [kept]}));
        let junction = count(&env, "posts_tags", &sys).await;
        assert_eq!(junction, 1);
    })
    .await;
}

#[tokio::test]
async fn a_refusal_anywhere_in_a_save_changes_nothing() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        let items = &env.services.items;
        for body in [
            json!({"title": "A", "tags": [{"name": "made first"}], "comments": [{"nope": 1}]}),
            json!({"title": "B", "tags": [{"name": "made first"}], "comments": {"update": [{"id": 999, "text": "x"}]}}),
            json!({"title": "C", "tags": [{"name": "made first"}, {"name": null, "extra": 1}]}),
            json!({"title": "D", "tags": [12345]}),
            json!({"title": "E", "tags": 7}),
        ] {
            let before = (count(&env, "posts", &sys).await, count(&env, "tags", &sys).await);
            let refused = items.create("posts", &body, &sys).await;
            assert!(refused.is_err(), "{body}");
            let after = (count(&env, "posts", &sys).await, count(&env, "tags", &sys).await);
            assert_eq!(before, after, "{body}: not even the post or the first tag was made");
        }
    })
    .await;
}

/// The editor may read and write posts, tags and the junction, but sees no tag called `secret` and may not make one
/// called `forbidden`.
async fn editor_with_policies(env: &Env, sys: &Caller) -> Caller {
    let roles = &env.services.roles;
    for coll in ["posts", "tags", "posts_tags"] {
        for privilege in ["select", "insert", "update", "delete"] {
            roles
                .set_grant("editor", coll, privilege, Some("allow"), None, sys)
                .await
                .unwrap();
        }
    }
    let see = json!({"role": "editor", "collection": "tags", "privilege": "select", "name": "no secrets",
                     "using": {"name": {"_neq": "secret"}}});
    roles.save_row_policy(None, &see, sys).await.unwrap();
    let make = json!({"role": "editor", "collection": "tags", "privilege": "insert", "name": "no forbidden",
                      "check": {"name": {"_neq": "forbidden"}}});
    roles.save_row_policy(None, &make, sys).await.unwrap();
    env.caller("editor@example.com", EDITOR_PW).await.unwrap()
}

/// What the editor writes through the field is checked like a write of its own: a tag the policy forbids undoes the whole save,
/// what the editor can not see can not be linked, and without the grant on the junction nothing is linked.
async fn writes_are_checked(env: &Env, (sys, editor): (&Caller, &Caller), post: Key) {
    let items = &env.services.items;
    // Writing: a tag the policy forbids makes the whole save fail, the post included.
    let before = count(env, "posts", sys).await;
    let bad = json!({"title": "Q", "tags": [{"name": "forbidden"}]});
    assert!(items.create("posts", &bad, editor).await.is_err());
    assert_eq!(count(env, "posts", sys).await, before);
    // Linking something the editor can not see is refused as if it did not exist.
    let unseen = items
        .create("tags", &json!({"name": "secret"}), sys)
        .await
        .unwrap();
    let hidden = items
        .update("posts", post, &json!({"tags": {"link": [unseen]}}), editor)
        .await;
    assert!(
        matches!(hidden, Err(ApiError::InvalidPayload(_))),
        "{hidden:?}"
    );
    // Without the grant on the junction the editor can neither read the links nor change them.
    env.services
        .roles
        .set_grant("editor", "posts_tags", "insert", Some("deny"), None, sys)
        .await
        .unwrap();
    let fresh = items
        .create("tags", &json!({"name": "fresh"}), sys)
        .await
        .unwrap();
    let denied = items
        .update("posts", post, &json!({"tags": {"link": [fresh]}}), editor)
        .await;
    let direct = items
        .create(
            "posts_tags",
            &json!({"posts_id": post, "tags_id": fresh}),
            editor,
        )
        .await;
    assert!(direct.is_err(), "direct insert: {direct:?}");
    assert!(denied.is_err(), "{denied:?}");
}

#[tokio::test]
async fn row_level_security_and_grants_apply_to_every_row_read_or_written_through_a_field() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        let items = &env.services.items;
        let secret = items
            .create("tags", &json!({"name": "secret"}), &sys)
            .await
            .unwrap();
        let open = items
            .create("tags", &json!({"name": "open"}), &sys)
            .await
            .unwrap();
        let post = items
            .create(
                "posts",
                &json!({"title": "P", "tags": [secret, open]}),
                &sys,
            )
            .await
            .unwrap();
        let editor = editor_with_policies(&env, &sys).await;
        let seen = read(&env, post, "tags.name", &editor).await;
        assert_eq!(
            seen,
            json!({"tags": [{"name": "open"}]}),
            "the policy hides the secret tag"
        );
        writes_are_checked(&env, (&sys, &editor), post).await;
    })
    .await;
}

#[tokio::test]
async fn a_field_with_no_column_is_not_a_column_for_filters_sorts_or_aggregates() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        let items = &env.services.items;
        items
            .create("posts", &json!({"title": "P"}), &sys)
            .await
            .unwrap();
        for (key, value) in [
            ("filter", r#"{"tags":{"_eq":1}}"#),
            ("sort", "tags"),
            ("aggregate[count]", "tags"),
        ] {
            let q = Query::parse(&[(key.to_string(), value.to_string())]).unwrap();
            let refused = items.list("posts", &q, &sys).await;
            assert!(
                matches!(refused, Err(ApiError::InvalidQuery(_))),
                "{key}: {refused:?}"
            );
        }
        // `*` does not read the links; a name does.
        let (all, _) = items.list("posts", &query("*"), &sys).await.unwrap();
        assert!(all[0].get("tags").is_none());
    })
    .await;
}

#[tokio::test]
async fn deleting_what_a_field_depends_on_takes_the_field_with_it() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        env.services
            .schema
            .delete_collection("tags", &sys)
            .await
            .unwrap();
        let posts = env
            .services
            .schema
            .model_view_of("posts", &sys)
            .await
            .unwrap();
        let names: Vec<&str> = posts.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(
            names,
            ["id", "title", "comments"],
            "the tags field went with the collection"
        );
        env.services
            .schema
            .delete_field("comments", "post", &sys)
            .await
            .unwrap();
        let posts = env
            .services
            .schema
            .model_view_of("posts", &sys)
            .await
            .unwrap();
        assert!(
            posts.field("comments").is_none(),
            "the comments field went with the field it reads"
        );
    })
    .await;
}
