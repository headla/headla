//! The keys a write puts into link columns are read once for each linked collection, whatever the number of items (issue #1445).
//!
//! New file: the closest is `relation_writes_tests.rs`, which is at the size limit; what a refused link answers is held against PostgreSQL in
//! `crates/services/tests/links_the_caller_may_read.rs`, which cannot count reads.

use crate::items::relation_world::{batches, everything, snap, world};
use crate::testing::services;
use headla_core::model::relations;
use headla_core::*;
use serde_json::json;

/// The refusal of the link `field` to the item `key` of `collection`.
fn no_item(field: &str, key: i64, collection: &str) -> ApiError {
    let why = format!("There is no item {key} in \"{collection}\" to link.");
    ApiError::UnknownReference(FieldError::new(field, why))
}

#[tokio::test]
async fn the_links_of_a_write_are_read_in_one_query_for_each_linked_collection() {
    let (s, f) = world(everything()).await;
    let anon = Caller::anon();
    let reads = || {
        f.items
            .target_reads
            .lock()
            .map(|mut r| std::mem::take(&mut *r))
            .unwrap()
    };
    let link = json!({"posts_id": 2, "tags_id": 3});
    s.items.create("posts_tags", &link, &anon).await.unwrap();
    assert_eq!(reads(), ["posts [2]", "tags [3]"]);

    // Two comments that name the same post, and one that names another, in one save of a third item.
    let comments = json!([{"text": "a"}, {"text": "b"}]);
    s.items
        .update(
            "posts",
            Key::from(2),
            &json!({"comments": {"create": comments}}),
            &anon,
        )
        .await
        .unwrap();
    assert!(reads().is_empty(), "the owner of a nested item is not read");
    let moved = json!([{"id": 1, "post": 2}, {"id": 2, "post": 1}, {"id": 3, "post": 1}]);
    let body = json!({"comments": {"update": moved}});
    s.items
        .update("posts", Key::from(1), &body, &anon)
        .await
        .unwrap();
    assert_eq!(reads(), ["posts [1, 2]"]);

    // A write without a link asks nothing and needs no batch.
    let before = batches(&f);
    for data in [json!({"text": "c"}), json!({"post": null})] {
        s.items
            .update("comments", Key::from(1), &data, &anon)
            .await
            .unwrap();
        s.items.create("comments", &data, &anon).await.unwrap();
    }
    assert_eq!((reads().len(), batches(&f)), (0, before));
}

// Closest test: the one above, whose keys are all there and written as the API writes them.
#[tokio::test]
async fn a_missing_key_is_refused_in_every_form_a_link_takes() {
    let (s, f) = world(everything()).await;
    let stored = || f.items.rows.lock().map(|r| r.clone()).unwrap();
    let (before, anon) = (stored(), Caller::anon());
    let refused = no_item("post", 99, "posts");
    for key in [json!(99), json!("99"), json!(" 99 "), json!(99.0)] {
        let body = json!({"text": "c", "post": key});
        let made = s.items.create("comments", &body, &anon).await;
        assert_eq!(made, Err(refused.clone()), "{body}");
        let id = Key::from(1);
        let done = s.items.update("comments", id, &body, &anon);
        assert_eq!(done.await, Err(refused.clone()), "{body}");
    }
    assert_eq!(stored(), before);
}

// Closest test: `an_item_that_the_same_save_makes_before_the_link_can_be_linked` in `tests/links_the_caller_may_read.rs`, whose link and
// target are in two collections, so no item can name itself or one of its own list.
#[tokio::test]
async fn an_item_may_name_itself_and_one_made_before_it_but_none_made_after_it() {
    let mut snap = snap(everything());
    let parent = relations::kind("m2o").map(|k| k.define("parent", "comments"));
    let mut collections = snap.collections.iter_mut();
    let comments = collections.find(|c| c.collection == "comments").unwrap();
    comments.fields.extend(parent);
    snap.link_keys();
    let (s, _) = services(snap);
    // The keys are numbers, which only an administrator gives (issue #1851).
    let sys = Caller::system(None);
    let own = json!({"id": 50, "text": "own", "parent": 50});
    let made = s.items.create("comments", &own, &sys).await;
    assert_eq!(made, Ok(Key::from(50)));
    let comment = |id: i64, parent: i64| json!({"id": id, "text": "c", "parent": parent});
    let post = |list: serde_json::Value| json!({"title": "P", "comments": {"create": list}});
    let before = post(json!([comment(60, 50), comment(61, 60)]));
    assert_eq!(
        s.items.create("posts", &before, &sys).await,
        Ok(Key::from(1))
    );
    let after = post(json!([comment(70, 71), comment(71, 50)]));
    let refused = s.items.create("posts", &after, &sys).await;
    assert_eq!(refused, Err(no_item("parent", 71, "comments")));
}
