//! A lock on linked items and the plan of their links read the links there are once (issue #1296).
//!
//! New file: the closest is `relation_writes_tests.rs`, which would be over 300 lines with this case.

use crate::items::relation_world::{everything, snap};
use crate::testing::services;
use headla_core::items::rules::Rule;
use headla_core::*;
use serde_json::json;

// The closest test is `a_locked_field_of_linked_items_takes_the_same_links_and_no_other` in `tests/calculated_fields.rs`: it says what a
// lock refuses. It cannot count reads: with two of them, a link made in between would pass the lock and then be taken away.
#[tokio::test]
async fn an_update_of_locked_links_reads_them_once() {
    let mut snap = snap(everything());
    let fields = snap.collections.iter_mut().flat_map(|c| &mut c.fields);
    for f in fields.filter(|f| f.field == "comments") {
        f.rules = vec![Rule {
            action: "readonly".into(),
            when: "true".into(),
            ..Rule::default()
        }];
    }
    let (s, f) = services(snap);
    let anon = Caller::anon();
    let first = json!({"title": "One", "comments": [{"text": "first"}]});
    let post = s.items.create("posts", &first, &anon).await.unwrap();
    let reads = || f.items.link_reads.lock().map(|r| r.clone()).unwrap();
    assert!(reads().is_empty(), "a new item has no links to read");

    let same = json!({"title": "Two", "comments": [1]});
    s.items.update("posts", post, &same, &anon).await.unwrap();
    assert_eq!(reads(), ["comments.post [1]"]);
}
