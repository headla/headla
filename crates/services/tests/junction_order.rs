//! The `link_order` that Headla fills in and reads links by is that of a junction only (issues #1840 and #1969), against real PostgreSQL. The closest test is
//! `a_junction_makes_random_keys_links_one_pair_once_and_keeps_link_order` in `id_type_links.rs`, which sends no `link_order`: with
//! this case it would pass 50 lines, and its file 300.

mod collections_common;

use collections_common::{blog, query, titled as collection};
use headla_core::model::recipes::RelationRequest;
use headla_core::{Caller, Field, FieldType, Key};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// Two values a request sends, neither of them one that Headla makes.
const SENT: [&str; 2] = [
    "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60",
    "00000000-0000-4000-8000-000000000001",
];

/// Posts and tags with a junction between them; the posts have a `link_order` of their own too.
async fn model(env: &Env, sys: &Caller) {
    let schema = &env.services.schema;
    for name in ["posts", "tags"] {
        let made = collection(name, "number");
        schema.create_collection(made, sys).await.unwrap();
    }
    let request = RelationRequest {
        collection: "posts".into(),
        related: "tags".into(),
        ..Default::default()
    };
    schema.create_relation("m2m", &request, sys).await.unwrap();
    let own = Field::new("link_order", FieldType::Uuid);
    schema.create_field("posts", own, sys).await.unwrap();
}

/// The `link_order` of an item, as it reads back.
async fn order(env: &Env, coll: &str, key: Key) -> String {
    let only = query(&[("fields", "link_order")]);
    let items = &env.services.items;
    let read = items.get(coll, key, &only, &Caller::system(None)).await;
    let read = read.unwrap();
    read["link_order"].as_str().unwrap_or_default().to_string()
}

#[tokio::test]
async fn link_order_is_filled_in_by_headla_in_a_junction_only() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        model(&env, &sys).await;
        let items = &env.services.items;
        let post = json!({"title": "One", "link_order": SENT[0]});
        let post = items.create("posts", &post, &sys).await.unwrap();
        let tag = json!({"title": "a"});
        let tag = items.create("tags", &tag, &sys).await.unwrap();
        let pair =
            json!({"posts_id": post.to_value(), "tags_id": tag.to_value(), "link_order": SENT[0]});
        let link = items.create("posts_tags", &pair, &sys).await.unwrap();
        assert_eq!(
            order(&env, "posts", post).await,
            SENT[0],
            "a person's own value is saved"
        );
        let made = order(&env, "posts_tags", link).await;
        assert!(
            !made.is_empty() && made != SENT[0],
            "Headla orders the link: {made:?}"
        );
        for (coll, key) in [("posts", post), ("posts_tags", link)] {
            let change = json!({"link_order": SENT[1]});
            items.update(coll, key, &change, &sys).await.unwrap();
        }
        assert_eq!(
            order(&env, "posts", post).await,
            SENT[1],
            "and may be changed"
        );
        assert_eq!(
            order(&env, "posts_tags", link).await,
            made,
            "the order of a link stays"
        );
    })
    .await;
}

// Closest test: the one above, whose collections have no field that lists links; with this case it would pass 50 lines.
/// Issue #1969: a `link_order` of a person's own does not order the children of a one-to-many: they come in the order of their keys.
#[tokio::test]
async fn children_with_a_link_order_of_their_own_read_back_in_key_order() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        blog(&env, &sys).await;
        let own = Field::new("link_order", FieldType::Uuid);
        let schema = &env.services.schema;
        schema.create_field("comments", own, &sys).await.unwrap();
        let items = &env.services.items;
        let post = items.create("posts", &json!({"title": "One"}), &sys).await;
        let post = post.unwrap();
        let sent = [json!(SENT[0]), json!(SENT[1]), json!(null)];
        for (text, order) in ["a", "b", "c"].iter().zip(sent) {
            let child = json!({"text": text, "post": post.to_value(), "link_order": order});
            items.create("comments", &child, &sys).await.unwrap();
        }
        let q = query(&[("fields", "comments.text")]);
        let read = items.get("posts", post, &q, &sys).await.unwrap();
        let want = json!([{"text": "a"}, {"text": "b"}, {"text": "c"}]);
        assert_eq!(read["comments"], want);
    })
    .await;
}

// Closest test: `an_index_is_listed_previewed_and_dropped_by_name` in `src/model/indexes_tests.rs`, whose fakes hold no links.
/// Issue #1969: the pair index of a junction stays while the junction has its `link_order`, so new links still get their place.
#[tokio::test]
async fn the_pair_index_of_a_junction_is_dropped_only_after_its_link_order() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        model(&env, &sys).await;
        let schema = &env.services.schema;
        let pair = schema.indexes("posts_tags", &sys).await.unwrap()[0].clone();
        let drop = || schema.delete_index("posts_tags", &pair.name, &sys);
        let refused = drop().await.expect_err("the junction needs it");
        assert_eq!(refused.status(), 400, "{refused:?}");
        let kept = schema.indexes("posts_tags", &sys).await.unwrap();
        assert_eq!(kept, std::slice::from_ref(&pair));
        let field = schema.delete_field("posts_tags", "link_order", &sys).await;
        field.unwrap();
        drop().await.unwrap();
        assert_eq!(schema.indexes("posts_tags", &sys).await.unwrap(), vec![]);
    })
    .await;
}
