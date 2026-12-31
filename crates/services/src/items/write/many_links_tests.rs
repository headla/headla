//! The links that the items of one list move, make and let go (issue #1446): each item is planned with what the items before it do to its
//! links, so a list ends as the same changes sent one by one.
//!
//! Closest existing test: `an_update_of_locked_links_reads_them_once` (`locked_links_tests.rs`) and the tests of `many_tests.rs`. They
//! cannot be extended: the first writes one item, and the second would be over 300 lines.

use super::many_tests::{change, make, state, N};
use crate::items::one_to_one_world;
use crate::items::relation_world::{everything, linked_values, rows_of, tag_names, world};
use crate::testing::actions;
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

async fn texts(s: &Services, post: i64) -> Vec<String> {
    linked_values(s, N(post), "comments", "text").await
}

#[tokio::test]
async fn a_link_that_moves_from_one_item_of_the_list_to_another_ends_where_the_last_one_puts_it() {
    // Comment 1 belongs to post 1. Post 2 takes it; what post 1 says after that no longer finds it.
    let (s, _) = world(everything()).await;
    let list = json!([{"id": 2, "comments": [1]}, {"id": 1, "comments": []}]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(1)]));
    assert_eq!(texts(&s, 2).await, ["first"]);
    assert_eq!(texts(&s, 1).await, Vec::<String>::new());
    // Post 2 takes it and post 1 takes it back.
    let (s, _) = world(everything()).await;
    let list = json!([{"id": 2, "comments": [1]}, {"id": 1, "comments": [1]}]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(1)]));
    assert_eq!(texts(&s, 1).await, ["first"]);
    // Post 2 takes it and lets it go again.
    let list = json!([{"id": 2, "comments": [1]}, {"id": 2, "comments": []}]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(2)]));
    assert_eq!(texts(&s, 2).await, Vec::<String>::new());
    // A change of the comment that leaves its post alone moves nothing: post 1 still finds it, and lets it go.
    let (s, _) = world(everything()).await;
    let reword = json!({"update": [{"id": 1, "text": "reworded"}]});
    let list = json!([{"id": 2, "comments": reword}, {"id": 1, "comments": []}]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(1)]));
    assert_eq!(texts(&s, 1).await, Vec::<String>::new());
    let (s, _) = world(everything()).await;
    // The same item twice: the second change sees that the first took the link away, and its tags too.
    let list = json!([
        {"id": 1, "comments": [], "tags": {"unlink": [1]}},
        {"id": 1, "comments": [1], "tags": [1, 2]}
    ]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(1), N(1)]));
    assert_eq!(texts(&s, 1).await, ["first"]);
    assert_eq!(tag_names(&s, N(1)).await, ["rust", "news"]);
}

/// Issue #1446: the links that an earlier change of the same item makes have no key until the list is written.
#[tokio::test]
async fn an_item_named_twice_ends_with_the_links_two_requests_would_leave() {
    let add = |tags: Value| json!({"id": 2, "tags": tags});
    for (second, names, rows) in [
        (json!({"link": [1]}), vec!["misc", "news"], 4),
        (json!([3]), vec!["misc"], 3),
        (json!([3, 1]), vec!["misc", "news"], 4),
        (json!([1]), vec!["news"], 3),
        (json!({"unlink": [3]}), vec![], 2),
        (json!([]), vec![], 2),
    ] {
        let (s, f) = world(everything()).await;
        let done = change(&s, "posts", json!([add(json!([3])), add(second.clone())])).await;
        assert_eq!(done, Ok(vec![N(2), N(2)]), "{second}");
        assert_eq!(tag_names(&s, N(2)).await, names, "{second}");
        assert_eq!(rows_of(&f, "posts_tags"), rows, "{second}");
    }
    // A tag that the first change makes is linked, and the second lets it go: the tag stays, its link does not.
    let (s, f) = world(everything()).await;
    let list = json!([add(json!({"create": [{"name": "fresh"}]})), add(json!([]))]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(2)]));
    assert_eq!(tag_names(&s, N(2)).await, Vec::<String>::new());
    assert_eq!((rows_of(&f, "tags"), rows_of(&f, "posts_tags")), (4, 2));
    // The link that was made and taken away is in the activity like any other.
    let entries: Vec<String> = actions(&f.log)
        .into_iter()
        .filter(|e| e.ends_with("posts_tags 3"))
        .collect();
    assert_eq!(entries, ["create posts_tags 3", "delete posts_tags 3"]);
}

#[tokio::test]
async fn comments_that_one_change_makes_are_kept_or_let_go_by_the_next_of_the_same_item() {
    let new = |text: &str| json!({"id": 2, "comments": {"create": [{"text": text}]}});
    let (s, f) = world(everything()).await;
    let done = change(&s, "posts", json!([new("a"), new("b")])).await;
    assert_eq!(done, Ok(vec![N(2), N(2)]));
    assert_eq!(texts(&s, 2).await, ["a", "b"]);
    let list = json!([new("c"), {"id": 2, "comments": [2]}, new("d")]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2); 3]));
    assert_eq!(texts(&s, 2).await, ["a", "d"]);
    assert_eq!(rows_of(&f, "comments"), 5, "what is let go is not removed");
    let log = actions(&f.log);
    assert!(log.contains(&"update comments 4".to_string()), "{log:?}");
}

/// A key that the request itself gives to a new item can be named by the items after it.
#[tokio::test]
async fn an_item_that_the_list_makes_with_a_key_can_be_linked_by_the_next_item() {
    let (s, f) = world(everything()).await;
    let list = json!([
        {"id": 1, "tags": {"create": [{"id": 50, "name": "own"}]}, "comments": {"create": [{"id": 60, "text": "own"}]}},
        {"id": 2, "tags": [50], "comments": [60]},
        {"id": 1, "tags": {"link": [50]}},
    ]);
    assert_eq!(change(&s, "posts", list).await, Ok(vec![N(1), N(2), N(1)]));
    assert_eq!(tag_names(&s, N(1)).await, ["news", "rust", "own"]);
    assert_eq!(tag_names(&s, N(2)).await, ["own"]);
    assert_eq!(rows_of(&f, "posts_tags"), 4, "no link is made twice");
    assert_eq!(
        (texts(&s, 1).await, texts(&s, 2).await),
        (vec!["first".to_string()], vec!["own".to_string()])
    );
    // Only the items before it count: one that a later item makes is not there yet.
    let before = state(&f);
    let make = json!({"id": 1, "tags": {"create": [{"id": 51, "name": "late"}]}});
    let early = change(&s, "posts", json!([{"id": 2, "tags": [51]}, make])).await;
    assert!(
        matches!(early, Err(ApiError::InvalidPayload(_))),
        "{early:?}"
    );
    assert_eq!(state(&f), before);
}

/// Issue #1556: new items of a list take links from each other as those of single requests do. The closest test is
/// `a_one_to_one_target_is_free_once_an_earlier_item_of_the_list_lets_it_go` (`many_one_to_one_tests.rs`); it cannot be extended, because it
/// changes items that are there.
#[tokio::test]
async fn new_items_of_a_list_find_the_links_the_items_before_them_took() {
    let (s, _) = world(everything()).await;
    let list = json!([{"title": "A", "comments": [1]}, {"title": "B", "comments": [1]}]);
    assert_eq!(make(&s, "posts", list).await, Ok(vec![N(3), N(4)]));
    let of = (texts(&s, 1).await, texts(&s, 3).await, texts(&s, 4).await);
    assert_eq!(of, (vec![], vec![], vec!["first".to_string()]));
    // Profile 2 is free until the first new person takes it.
    let (s, f) = one_to_one_world::world(vec![]).await;
    let before = state(&f);
    let list = json!([{"name": "Dee", "profile": 2}, {"name": "Eve", "profile": 2}]);
    let taken = make(&s, "users", list).await;
    assert!(
        matches!(&taken, Err(ApiError::Conflict(m)) if m.contains("already linked")),
        "{taken:?}"
    );
    assert_eq!(state(&f), before);
}

/// The rows of a junction can be items of a one-to-many too, so one item of the list can take a row from another.
#[tokio::test]
async fn a_junction_row_that_moves_to_another_item_is_a_link_of_that_one_from_then_on() {
    // Row 1 links post 1 to the tag news, row 2 to the tag rust.
    let take = json!({"id": 2, "links": [1]});
    let retag = json!({"id": 2, "links": {"update": [{"id": 1, "tags_id": 3}]}});
    // Post 1 takes row 1 back and lets go of both its links.
    let back = json!({"id": 1, "links": {"link": [1]}});
    let first = json!(["rust"]);
    for (list, one, two, rows) in [
        (
            json!([take, {"id": 1, "tags": []}]),
            json!([]),
            json!(["news"]),
            1,
        ),
        (
            json!([take, {"id": 2, "tags": [3]}]),
            first.clone(),
            json!(["misc"]),
            2,
        ),
        (
            json!([take, {"id": 2, "tags": {"link": [1, 3]}}]),
            first.clone(),
            json!(["news", "misc"]),
            3,
        ),
        (
            json!([take, retag, {"id": 2, "tags": {"link": [3]}}]),
            first,
            json!(["misc"]),
            2,
        ),
        (
            json!([take, back, {"id": 1, "tags": []}]),
            json!([]),
            json!([]),
            0,
        ),
    ] {
        let (s, f) = world(everything()).await;
        let mut links = Field::new("links", headla_core::model::types::o2m::TYPE);
        links.related_collection = Some("posts_tags".into());
        links.related_field = Some("posts_id".into());
        f.snap.snap.lock().unwrap().collections[0]
            .fields
            .push(links);
        let done = change(&s, "posts", list.clone()).await;
        assert!(done.is_ok(), "{list}: {done:?}");
        // Only a row that the list gives to the very item whose tags change is read for its tag; in the first list that is another item.
        let read = f.items.target_reads.lock().map(|r| r.clone()).unwrap();
        let rows_read: Vec<&String> = read
            .iter()
            .filter(|r| r.starts_with("posts_tags "))
            .collect();
        let given = one != json!([]) || rows == 0;
        assert_eq!(rows_read.len(), usize::from(given), "{list}: {read:?}");
        assert_eq!(json!(tag_names(&s, N(1)).await), one, "{list}");
        assert_eq!(json!(tag_names(&s, N(2)).await), two, "{list}");
        assert_eq!(rows_of(&f, "posts_tags"), rows, "{list}");
    }
}

/// Issue #1606. Closest test: the first of this file, whose collections have no rules, so its planned writes hold the key as it is stored.
#[tokio::test]
async fn a_link_in_any_form_its_column_takes_is_seen_by_the_items_after_it() {
    let ruled = |f: &crate::testing::Fakes| {
        let mut live = f.snap.snap.lock().unwrap();
        for c in &mut live.collections {
            c.fields[1].rules = vec![headla_core::items::rules::Rule {
                action: "show".into(),
                when: "true".into(),
                ..Default::default()
            }];
        }
    };
    for two in [json!(2), json!(" 2 "), json!(2.0)] {
        // Post 2 takes comment 1 through the comment's own field, and then lets go of all it has.
        let (s, f) = world(everything()).await;
        ruled(&f);
        let take = json!({"update": [{"id": 1, "post": two}]});
        let list = json!([{"id": 2, "comments": take}, {"id": 2, "comments": []}]);
        assert_eq!(change(&s, "posts", list).await, Ok(vec![N(2), N(2)]));
        assert_eq!(texts(&s, 2).await, Vec::<String>::new(), "{two}");
        // Profile 2 goes to Bo, so it is not free for Ada.
        let (s, f) = one_to_one_world::world(vec![]).await;
        ruled(&f);
        let ada = json!({"id": 1, "name": "Ada", "profile": 2});
        let list = json!([{"id": 2, "user": two}, {"id": 3, "user": ada}]);
        let taken = change(&s, "profiles", list).await;
        assert!(
            matches!(&taken, Err(ApiError::Conflict(_))),
            "{two}: {taken:?}"
        );
    }
}
