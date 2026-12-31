//! Several items made (issue #1556), changed or removed (issue #1446) in one request: saved whole or not at all, one activity
//! entry and one event for each item.
//! What the items of a list do to the links of each other is in `many_links_tests.rs`.
//!
//! Closest existing tests: `a_failure_while_the_batch_runs_undoes_the_whole_batch` (`relation_writes_tests.rs`) and
//! `committed_changes_are_announced_and_refused_ones_are_not` (`items_tests.rs`). They cannot be extended: both write one item.

use crate::items::relation_world::{batches, everything, snap, world};
use crate::testing::{actions, next_event, services, Fakes};
use crate::Services;
use headla_core::items::rules::Rule;
use headla_core::*;
use serde_json::{json, Value};

pub(super) const N: fn(i64) -> Key = Key::Number;

/// Change the items of `coll` that `list` names, each by its `id`.
pub(super) async fn change(s: &Services, coll: &str, list: Value) -> ApiResult<Vec<Key>> {
    let list = list.as_array().cloned().unwrap_or_default();
    let changes: Vec<(String, &Value)> = list.iter().map(|v| (v["id"].to_string(), v)).collect();
    s.items
        .update_many(coll, &changes, &Caller::system(None))
        .await
}

/// Make the items of `list` in `coll`.
pub(super) async fn make(s: &Services, coll: &str, list: Value) -> ApiResult<Vec<Key>> {
    let list = list.as_array().cloned().unwrap_or_default();
    s.items
        .create_many(coll, &list, &Caller::system(None))
        .await
}

async fn remove(s: &Services, coll: &str, keys: &[&str]) -> ApiResult<()> {
    let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    s.items
        .delete_many(coll, &keys, &Caller::system(None))
        .await
}

/// Everything the store holds, and the activity entries.
pub(super) fn state(f: &Fakes) -> (String, Vec<String>) {
    let rows = f.items.rows.lock().map(|r| format!("{r:?}"));
    (rows.unwrap_or_default(), actions(&f.log))
}

#[tokio::test]
async fn a_list_with_one_bad_item_changes_nothing_and_says_what_that_item_would_get() {
    let (s, f) = world(everything()).await;
    let mut events = s.ctx.events.subscribe();
    let before = state(&f);
    let missing = Err(ApiError::not_found("Item not found."));
    let good = json!({"id": 1, "title": "Changed"});
    let gone = change(&s, "posts", json!([good, {"id": 99, "title": "x"}])).await;
    assert_eq!(gone, missing.clone().map(|()| vec![]));
    let no_key = change(&s, "posts", json!([good, {"id": "no-key", "title": "x"}])).await;
    assert_eq!(no_key, missing.clone().map(|()| vec![]));
    let bad = change(&s, "posts", json!([good, {"id": 2, "nope": 1}])).await;
    assert!(matches!(bad, Err(ApiError::InvalidPayload(_))), "{bad:?}");
    assert_eq!(remove(&s, "tags", &["1", "99"]).await, missing);
    // A new item is refused in the words it would get on its own.
    for bad in [json!({"nope": 1}), json!("no object"), json!({"id": "x"})] {
        let alone = s.items.create("posts", &bad, &Caller::system(None)).await;
        let made = make(&s, "posts", json!([{"title": "New"}, bad])).await;
        assert!(made.is_err(), "{bad}");
        assert_eq!(made, alone.map(|id| vec![id]), "{bad}");
    }
    assert_eq!(state(&f), before, "no item changed and nothing is logged");
    // The next event is the one of a change that works: the refused ones announced none.
    assert_eq!(remove(&s, "tags", &["3"]).await, Ok(()));
    let next = next_event(&mut events).await.map(|e| e.name.clone());
    assert_eq!(next.as_deref(), Some("item.deleted"));
}

/// Issue #1446: a value is checked while its item is planned, and a form rule while the list is written.
#[tokio::test]
async fn a_list_whose_last_item_breaks_a_value_check_or_a_form_rule_changes_nothing() {
    let mut snap = snap(everything());
    let text = |f: &&mut Field| f.field == "text";
    let comments = snap
        .collections
        .iter_mut()
        .filter(|c| c.collection == "comments");
    for f in comments.flat_map(|c| &mut c.fields).filter(text) {
        f.rules = vec![Rule {
            action: "valid".into(),
            when: "text != \"rude\"".into(),
            message: Some("Stay polite.".into()),
            ..Rule::default()
        }];
    }
    let (s, f) = services(snap);
    let sys = Caller::system(None);
    for (coll, field) in [("posts", "title"), ("comments", "text")] {
        for _ in 0..2 {
            let item = json!({ field: "Old" });
            s.items.create(coll, &item, &sys).await.unwrap();
        }
    }
    let mut events = s.ctx.events.subscribe();
    let before = state(&f);
    let kind = json!([{"id": 1, "title": "New"}, {"id": 2, "title": [1]}]);
    let kind = change(&s, "posts", kind).await.unwrap_err();
    assert_eq!(kind.field_errors()[0].field, "title", "{kind:?}");
    let rude = json!([{"id": 1, "text": "New"}, {"id": 2, "text": "rude"}]);
    let rude = change(&s, "comments", rude).await.unwrap_err();
    let rude = &rude.field_errors()[0];
    assert_eq!(
        (rude.field.as_str(), rude.message.as_str()),
        ("text", "Stay polite.")
    );
    let rude_new = json!([{"text": "New"}, {"text": "rude"}]);
    let rude_new = make(&s, "comments", rude_new).await.unwrap_err();
    assert_eq!(&rude_new.field_errors()[0], rude);
    assert_eq!(state(&f), before, "no item changed and nothing is logged");
    // The next event is the one of a list that works: the refused ones announced none.
    let good = json!([{"id": 2, "text": "kind"}]);
    assert_eq!(change(&s, "comments", good).await, Ok(vec![N(2)]));
    let next = next_event(&mut events).await;
    let next = next.map(|e| (e.name.clone(), Key::read_value(&e.data["id"])));
    assert_eq!(next, Some(("item.updated".to_string(), Some(N(2)))));
}

#[tokio::test]
async fn a_list_that_works_is_one_batch_with_an_entry_and_an_event_for_each_item() {
    let (s, f) = world(everything()).await;
    let mut events = s.ctx.events.subscribe();
    let start = actions(&f.log).len();
    let changed = change(
        &s,
        "posts",
        json!([{"id": 2, "title": "B"}, {"id": 1, "title": "A"}]),
    )
    .await;
    assert_eq!(changed, Ok(vec![N(2), N(1)]), "in the order of the list");
    // A key named twice is one item to remove.
    assert_eq!(remove(&s, "tags", &["3", "2", "3"]).await, Ok(()));
    assert_eq!(batches(&f), 2, "one batch for each request");
    let log = actions(&f.log);
    let entries = [
        "update posts 2",
        "update posts 1",
        "delete tags 3",
        "delete tags 2",
    ];
    assert_eq!(log[start..], entries.map(String::from));
    let mut seen = vec![];
    for _ in 0..4 {
        let e = next_event(&mut events).await;
        seen.extend(e.map(|e| (e.name.clone(), Key::read_value(&e.data["id"]))));
    }
    let event = |name: &str, id| (name.to_string(), Some(N(id)));
    let (updated, deleted) = ("item.updated", "item.deleted");
    assert_eq!(
        seen,
        [
            event(updated, 2),
            event(updated, 1),
            event(deleted, 3),
            event(deleted, 2)
        ]
    );
    // A list of nothing does nothing.
    assert_eq!(change(&s, "posts", json!([])).await, Ok(vec![]));
    assert_eq!(remove(&s, "tags", &[]).await, Ok(()));
    assert_eq!(batches(&f), 2);
}

/// Issue #1556. The closest test is `a_list_that_works_is_one_batch_with_an_entry_and_an_event_for_each_item` above; it cannot be extended,
/// because it is already 50 lines long.
#[tokio::test]
async fn a_list_of_new_items_is_one_batch_and_answers_their_keys_in_the_order_sent() {
    let (s, f) = world(everything()).await;
    let mut events = s.ctx.events.subscribe();
    let start = actions(&f.log).len();
    // The first item brings a comment, so the keys of the list are not those of the first writes; the second gives its own key.
    let list = json!([
        {"title": "A", "comments": [{"text": "of A"}]},
        {"title": "B", "id": 9},
        {"title": "C"}
    ]);
    let made = make(&s, "posts", list).await;
    assert_eq!(made, Ok(vec![N(3), N(9), N(10)]));
    assert_eq!(batches(&f), 1);
    let entries = [
        "create posts 3",
        "create comments 2",
        "create posts 9",
        "create posts 10",
    ];
    assert_eq!(actions(&f.log)[start..], entries.map(String::from));
    for (coll, id) in [("posts", 3), ("comments", 2), ("posts", 9), ("posts", 10)] {
        let e = next_event(&mut events).await.unwrap();
        let said = (e.name.as_str(), &e.data["collection"], &e.data["id"]);
        assert_eq!(said, ("item.created", &json!(coll), &json!(id)));
    }
    assert_eq!(make(&s, "posts", json!([])).await, Ok(vec![]));
    assert_eq!(batches(&f), 1, "a list of nothing does nothing");
}

#[tokio::test]
async fn a_caller_without_the_right_changes_no_item_of_a_list() {
    let reads = everything()
        .into_iter()
        .filter(|g| g.privilege == "select")
        .collect();
    let (s, f) = world(reads).await;
    let before = state(&f);
    let anon = Caller::anon();
    let title = json!({"title": "x"});
    let list = [("1".to_string(), &title)];
    // An empty list is refused like a full one.
    for new in [vec![title.clone()], vec![]] {
        let made = s.items.create_many("posts", &new, &anon).await;
        assert_eq!(made, Err(ApiError::Forbidden));
    }
    let changed = s.items.update_many("posts", &list, &anon).await;
    assert_eq!(changed, Err(ApiError::Forbidden));
    let removed = s.items.delete_many("posts", &["1".into()], &anon).await;
    assert_eq!(removed, Err(ApiError::Forbidden));
    assert_eq!(state(&f), before);
}

#[tokio::test]
async fn one_request_makes_at_most_five_thousand_changes_nested_ones_included() {
    let (s, f) = world(everything()).await;
    let before = state(&f);
    let why = "One request can make at most 5000 changes.";
    let refused = |r: ApiResult<()>| assert_eq!(r, Err(ApiError::invalid_payload(why)));
    let title = json!({"title": "x"});
    let sys = Caller::system(None);
    let mut keys = vec!["1".to_string(); 5001];
    let all: Vec<(String, &Value)> = keys.iter().map(|k| (k.clone(), &title)).collect();
    refused(s.items.update_many("posts", &all, &sys).await.map(|_| ()));
    refused(s.items.delete_many("posts", &keys, &sys).await);
    let new = vec![title.clone(); 5001];
    refused(s.items.create_many("posts", &new, &sys).await.map(|_| ()));
    // Six items that each make 999 comments are 6,000 changes; the count goes on from one item to the next.
    let comments = json!({"comments": {"create": vec![json!({"text": "x"}); 999]}});
    let six: Vec<(String, &Value)> = (0..6).map(|_| ("1".to_string(), &comments)).collect();
    refused(s.items.update_many("posts", &six, &sys).await.map(|_| ()));
    let new = vec![comments.clone(); 6];
    refused(s.items.create_many("posts", &new, &sys).await.map(|_| ()));
    // Each of ten items links 1,000 comments (post 1 has one of them already), the fifth 997: write 5,001 is its last. Links are counted
    // while the list is planned, so the links of the five items after it are never looked up.
    let link = |n: i64| json!({"comments": {"link": (1..=n).collect::<Vec<i64>>()}});
    let (most, fewer) = (link(1000), link(997));
    let ten = (1..=10).map(|id| (id.to_string(), if id == 5 { &fewer } else { &most }));
    let ten: Vec<(String, &Value)> = ten.collect();
    let looked_up = || f.items.link_reads.lock().map(|r| r.len()).unwrap();
    let start = looked_up();
    refused(s.items.update_many("posts", &ten, &sys).await.map(|_| ()));
    assert_eq!(looked_up() - start, 5);
    assert_eq!(state(&f), before);
    // Exactly 5,000 are allowed.
    keys.pop();
    assert_eq!(s.items.delete_many("tags", &keys, &sys).await, Ok(()));
    let new = vec![json!({"name": "x"}); 5000];
    let made = s.items.create_many("tags", &new, &sys).await;
    assert_eq!(made.map(|ids| ids.len()), Ok(5000));
}
