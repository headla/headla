//! Writing a field with no column (issue #217): the item and what the field creates, updates, links or unlinks are one
//! batch in one transaction; each write is checked like a write of its own; a list names the whole set; one refusal
//! changes nothing.

use crate::items::relation_world::{batches, everything, open, rows_of, tag_names, world};
use crate::testing::actions;
use headla_core::*;
use serde_json::{json, Value};

/// The grants of a caller that may read and write everything except `without`, which it may only read.
fn all_but(without: &str) -> Vec<Grant> {
    everything()
        .into_iter()
        .filter(|g| g.collection != without || g.privilege == "select")
        .collect()
}

#[tokio::test]
async fn an_item_is_saved_with_its_tags_in_one_batch() {
    let (s, f) = world(everything()).await;
    let before = batches(&f);
    let body = json!({"title": "Three", "tags": [3, {"name": "fresh"}]});
    let id = s
        .items
        .create("posts", &body, &Caller::anon())
        .await
        .unwrap();
    assert_eq!(batches(&f), before + 1, "one request is one batch");
    assert_eq!(
        tag_names(&s, id).await,
        ["fresh", "misc"],
        "new items first, then the links"
    );
    assert_eq!(rows_of(&f, "tags"), 4, "the new tag was made");
    assert_eq!(rows_of(&f, "posts_tags"), 4, "two links before, two now");
}

#[tokio::test]
async fn a_list_names_the_whole_set_so_what_is_not_named_is_unlinked() {
    let (s, _) = world(everything()).await;
    let anon = Caller::anon();
    s.items
        .update("posts", Key::Number(1), &json!({"tags": [2, 3]}), &anon)
        .await
        .unwrap_or_default();
    assert_eq!(tag_names(&s, Key::Number(1)).await, ["rust", "misc"]);
    s.items
        .update("posts", Key::Number(1), &json!({"tags": []}), &anon)
        .await
        .unwrap_or_default();
    assert!(tag_names(&s, Key::Number(1)).await.is_empty());
    s.items
        .update("posts", Key::Number(1), &json!({"tags": [1, 1, 1]}), &anon)
        .await
        .unwrap_or_default();
    assert_eq!(
        tag_names(&s, Key::Number(1)).await,
        ["news"],
        "a key named twice links once"
    );
}

#[tokio::test]
async fn an_object_changes_the_set_without_naming_all_of_it() {
    let (s, _) = world(everything()).await;
    let anon = Caller::anon();
    let change = json!({"tags": {"link": [3], "unlink": [1], "create": [{"name": "x"}], "update": [{"id": 2, "name": "rustlang"}]}});
    s.items
        .update("posts", Key::Number(1), &change, &anon)
        .await
        .unwrap_or_default();
    assert_eq!(
        tag_names(&s, Key::Number(1)).await,
        ["rustlang", "x", "misc"]
    );
}

#[tokio::test]
async fn a_one_to_many_links_unlinks_and_creates_the_items_that_point_back() {
    let (s, f) = world(everything()).await;
    let anon = Caller::anon();
    let extra = s
        .items
        .create("comments", &json!({"text": "loose"}), &anon)
        .await
        .unwrap();
    let change = json!({"comments": {"link": [extra], "create": [{"text": "new"}]}});
    s.items
        .update("posts", Key::Number(1), &change, &anon)
        .await
        .unwrap_or_default();
    let q = Query {
        fields: vec!["comments.text".into()],
        ..Query::default()
    };
    let got = s
        .items
        .get("posts", Key::Number(1), &q, &anon)
        .await
        .unwrap_or_default();
    let texts: Vec<&str> = got["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["text"].as_str())
        .collect();
    assert_eq!(texts, ["first", "loose", "new"]);
    s.items
        .update(
            "posts",
            Key::Number(1),
            &json!({"comments": {"unlink": [extra]}}),
            &anon,
        )
        .await
        .unwrap_or_default();
    let rows = f.items.rows.lock().map(|r| r.clone()).unwrap_or_default();
    let loose = rows
        .iter()
        .find(|r| r.0 == "comments" && r.1 == extra)
        .map(|r| r.2["post"].clone());
    assert_eq!(
        loose,
        Some(Value::Null),
        "the item stays and points at nothing"
    );
}

#[tokio::test]
async fn every_write_of_the_batch_is_checked_and_a_refusal_changes_nothing() {
    for (without, body) in [
        (
            "tags",
            json!({"title": "N", "tags": [{"name": "may not be made"}]}),
        ),
        ("posts_tags", json!({"title": "N", "tags": [1]})),
        (
            "comments",
            json!({"title": "N", "comments": [{"text": "x"}]}),
        ),
    ] {
        let (s, f) = world(all_but(without)).await;
        let (posts, links, done) = (rows_of(&f, "posts"), rows_of(&f, "posts_tags"), batches(&f));
        let refused = s.items.create("posts", &body, &Caller::anon()).await;
        assert!(
            matches!(refused, Err(ApiError::Forbidden)),
            "{without}: {refused:?}"
        );
        assert_eq!(
            (rows_of(&f, "posts"), rows_of(&f, "posts_tags"), batches(&f)),
            (posts, links, done),
            "{without}: not even the post was made"
        );
    }
}

#[tokio::test]
async fn a_failure_while_the_batch_runs_undoes_the_whole_batch() {
    let (s, f) = world(everything()).await;
    let (posts, tags) = (rows_of(&f, "posts"), rows_of(&f, "tags"));
    let body = json!({"title": "Half", "tags": [{"name": "made first"}], "comments": {"update": [{"id": 999, "text": "x"}]}});
    let failed = s.items.create("posts", &body, &Caller::anon()).await;
    assert!(matches!(failed, Err(ApiError::NotFound(_))), "{failed:?}");
    assert_eq!((rows_of(&f, "posts"), rows_of(&f, "tags")), (posts, tags));
}

#[tokio::test]
async fn what_is_linked_has_to_exist_and_be_readable_and_a_value_has_to_be_a_change() {
    let (s, _) = world(everything()).await;
    let anon = Caller::anon();
    let bad_key = s
        .items
        .update("posts", Key::Number(1), &json!({"tags": [99]}), &anon)
        .await;
    assert!(matches!(bad_key, Err(ApiError::InvalidPayload(m)) if m.contains("99")));
    for value in [
        json!(5),
        json!(true),
        json!(["x"]),
        json!([[1]]),
        json!({"drop": [1]}),
        json!({"update": [{"name": "no id"}]}),
    ] {
        let r = s
            .items
            .update("posts", Key::Number(1), &json!({"tags": value}), &anon)
            .await;
        assert!(
            matches!(r, Err(ApiError::Invalid(_) | ApiError::InvalidPayload(_))),
            "{value}: {r:?}"
        );
    }
    assert_eq!(
        tag_names(&s, Key::Number(1)).await,
        ["news", "rust"],
        "nothing changed"
    );
    let (s, _) = world(
        open("select", &["posts"])
            .into_iter()
            .chain(open("update", &["posts"]))
            .collect(),
    )
    .await;
    let blind = s
        .items
        .update(
            "posts",
            Key::Number(1),
            &json!({"tags": {"unlink": [1]}}),
            &anon,
        )
        .await;
    assert!(matches!(blind, Err(ApiError::Forbidden)), "{blind:?}");
}

#[tokio::test]
async fn too_many_items_in_one_field_are_refused() {
    let (s, _) = world(everything()).await;
    let many: Vec<Value> = (0..1001).map(|_| json!(1)).collect();
    let r = s
        .items
        .update(
            "posts",
            Key::Number(1),
            &json!({"tags": {"link": many}}),
            &Caller::anon(),
        )
        .await;
    assert!(matches!(r, Err(ApiError::Invalid(_))), "{r:?}");
}

#[tokio::test]
async fn every_change_of_the_batch_is_in_the_activity_log() {
    let (s, f) = world(everything()).await;
    let start = actions(&f.log).len();
    // An item that is changed and linked: a tag needs a row of the junction too, a comment holds the link itself (issue #1344).
    let body = json!({"title": "Logged", "tags": [{"id": 3, "name": "k"}, {"name": "fresh"}], "comments": [{"id": 1, "text": "m"}]});
    s.items.create("posts", &body, &Caller::anon()).await.ok();
    let log = actions(&f.log);
    assert_eq!(
        log[start..],
        [
            "create posts 3",
            "create tags 4",
            "create posts_tags 3",
            "update tags 3",
            "create posts_tags 4",
            "update comments 1"
        ]
        .map(String::from)
    );
    // Issue #813: every write of a batch keeps for the outbox the event its kind announces, links and removals too.
    let events = [
        ("create", "item.created"),
        ("update", "item.updated"),
        ("delete", "item.deleted"),
    ];
    s.ctx.start_jobs_on(&events.map(|(_, e)| e));
    let start = actions(&f.log).len();
    let change = json!({"tags": {"link": [3], "unlink": [1], "create": [{"name": "x"}], "update": [{"id": 2, "name": "y"}]}, "comments": {"create": [{"text": "z"}]}});
    s.items
        .update("posts", Key::Number(1), &change, &Caller::anon())
        .await
        .ok();
    let kept = f
        .log
        .lock()
        .map(|l| l[start..].to_vec())
        .unwrap_or_default();
    for (action, _) in events {
        assert!(kept.iter().any(|a| a.action == action), "{action}");
    }
    for a in kept {
        let want = events.iter().find(|e| e.0 == a.action).map(|e| e.1);
        assert_eq!(a.attach.event.as_deref(), want, "{}", a.action);
    }
}

#[tokio::test]
async fn a_payload_that_does_not_name_a_relation_field_writes_as_before() {
    let (s, f) = world(everything()).await;
    let before = batches(&f);
    s.items
        .update(
            "posts",
            Key::Number(2),
            &json!({"title": "Plain"}),
            &Caller::anon(),
        )
        .await
        .unwrap_or_default();
    assert_eq!(
        batches(&f),
        before,
        "no batch for a write with no relation field"
    );
}
