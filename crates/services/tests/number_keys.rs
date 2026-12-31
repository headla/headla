//! Who may give a number key, and which one (issue #1851), against real PostgreSQL: a caller who is no administrator gives none, in
//! whatever way the new item is sent, and an administrator gives one from 1 to the documented largest.
//!
//! The closest test is `a_key_given_by_the_caller_must_be_of_the_collections_kind` in `id_types.rs`: it is about the kind of a key, sent
//! by the server itself, and this needs callers with grants and the collections of a blog with links.

mod collections_common;

use collections_common::{blog, collection_of};
use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiError, ApiResult, Caller, Key, ANON_ROLE};
use headla_testkit::{with_env, Env, EDITOR_PW};
use serde_json::{json, Value};

const ALL: [&str; 4] = ["posts", "tags", "comments", "labelled"];

/// The largest key that `docs/limits.md` allows.
const LARGEST: i64 = 9_007_199_253_740_991;

/// The blog, whose posts have `labels` too: tags linked through `labelled`, a junction whose rows have number keys, and `pages` with
/// UUID keys.
async fn world(env: &Env, sys: &Caller) {
    blog(env, sys).await;
    let schema = &env.services.schema;
    let labels = RelationRequest {
        collection: "posts".into(),
        related: "tags".into(),
        alias: Some("labels".into()),
        junction: Some("labelled".into()),
        junction_id_type: Some("number".into()),
        ..Default::default()
    };
    schema.create_relation("m2m", &labels, sys).await.unwrap();
    let pages = collection_of("pages", "uuid4", "title", true);
    schema.create_collection(pages, sys).await.unwrap();
}

/// Every right on the collections of the blog for `role`.
async fn open_to(env: &Env, role: &str) {
    let sys = Caller::system(None);
    for coll in ALL.into_iter().chain(["pages"]) {
        for privilege in ["select", "insert", "update"] {
            let roles = &env.services.roles;
            let given = roles.set_grant(role, coll, privilege, Some("allow"), None, &sys);
            given.await.unwrap();
        }
    }
}

/// How many items the collections of the blog hold.
async fn rows(env: &Env) -> Vec<i64> {
    let mut all = vec![];
    for coll in ALL {
        let sql = format!("SELECT count(*) FROM {coll}");
        let count = sqlx::query_scalar(sqlx::AssertSqlSafe(sql));
        all.push(count.fetch_one(&env.db.pool).await.unwrap());
    }
    all
}

/// The field and the reason of a refusal with 400, or what came instead.
fn refused<T: std::fmt::Debug>(done: ApiResult<T>) -> (String, &'static str) {
    match done {
        Err(ApiError::Invalid(list)) if list.len() == 1 => (list[0].field.clone(), list[0].code),
        other => (format!("{other:?}"), ""),
    }
}

/// Each way to send a new item with a number key, as `who`: all refused at `id`.
async fn gives_no_key(env: &Env, post: Key, who: &Caller) {
    let items = &env.services.items;
    let only = ("id".to_string(), "ADMINISTRATOR_ONLY");
    let far = i64::MAX;
    for new in [
        json!({"id": far, "title": "x"}),
        json!({"id": 7, "title": "x"}),
        json!({"title": "x", "comments": {"create": [{"id": far, "text": "x"}]}}),
        json!({"title": "x", "labels": {"create": [{"id": far, "name": "x"}]}}),
    ] {
        assert_eq!(
            refused(items.create("posts", &new, who).await),
            only,
            "{new}"
        );
        let list = [json!({"title": "good"}), new.clone()];
        let many = items.create_many("posts", &list, who).await;
        assert_eq!(refused(many), only, "in a list: {new}");
        if new.get("id").is_none() {
            let change = items.update("posts", post, &new, who).await;
            assert_eq!(refused(change), only, "in a change: {new}");
        }
    }
    let row = json!({"id": far, "posts_id": post.to_value(), "tags_id": 1});
    assert_eq!(refused(items.create("labelled", &row, who).await), only);
}

#[tokio::test]
async fn only_an_administrator_gives_a_number_key() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let items = &env.services.items;
        world(&env, &sys).await;
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        open_to(&env, &editor.roles[0]).await;
        open_to(&env, ANON_ROLE).await;
        let tag = items.create("tags", &json!({"name": "news"}), &sys).await;
        assert_eq!(tag, Ok(Key::Number(1)));
        let post = items
            .create("posts", &json!({"title": "One"}), &sys)
            .await
            .unwrap();
        for (next, who) in [(2, &editor), (3, &Caller::anon())] {
            let before = rows(&env).await;
            gives_no_key(&env, post, who).await;
            assert_eq!(rows(&env).await, before, "nothing is written");
            // The next plain item gets the next key, and naming an item that is there is no given key.
            let plain =
                json!({"id": null, "title": "Next", "labels": [1], "comments": [{"text": "a"}]});
            let made = items.create("posts", &plain, who).await;
            assert_eq!(made, Ok(Key::Number(next)));
            let change = json!({"id": 99, "labels": {"update": [{"id": 1, "name": "News"}]}});
            assert_eq!(items.update("posts", post, &change, who).await, Ok(()));
            // An app that works offline makes its own UUIDs.
            let own = Key::random();
            let page = json!({"id": own.to_value(), "title": "Offline"});
            assert_eq!(items.create("pages", &page, who).await, Ok(own));
        }
    })
    .await;
}

#[tokio::test]
async fn an_administrator_gives_a_key_a_client_can_hold_and_the_next_item_follows_it() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let items = &env.services.items;
        blog(&env, &sys).await;
        let new = |id: Value| json!({"id": id, "title": "x"});
        for id in [0, -1, i64::MIN, LARGEST + 1, i64::MAX] {
            let one = refused(items.create("posts", &new(json!(id)), &sys).await);
            assert_eq!(one, ("id".to_string(), "INVALID_VALUE"), "{id}");
        }
        let plain = json!({"title": "plain"});
        for (given, next) in [(500, 501), (LARGEST, LARGEST + 1)] {
            let made = items.create("posts", &new(json!(given)), &sys).await;
            assert_eq!(made, Ok(Key::Number(given)));
            assert_eq!(
                items.create("posts", &plain, &sys).await,
                Ok(Key::Number(next))
            );
        }
    })
    .await;
}
