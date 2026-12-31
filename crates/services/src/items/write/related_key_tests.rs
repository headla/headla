//! The related keys of a nested change are read as keys of the related collection (issue #996): a key of another kind is refused at the
//! field before anything is read or written, wherever it stands in the change (issue #1087), and a key of the right kind links,
//! changes and unlinks.
//!
//! Closest existing test: `what_is_linked_has_to_exist_and_be_readable_and_a_value_has_to_be_a_change` in `relation_writes_tests.rs`. It
//! cannot be extended: its world has number keys only, and that file is at the size limit.

use crate::items::one_to_one_world;
use crate::items::relation_world::{batches, everything, linked_values, snap};
use crate::testing::{grant, services, Fakes};
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

const UUID: &str = "0190c0de-0000-7000-8000-000000000001";
const TEXT_KEY: &str = "a text key (1 to 64 letters, digits, - or _, starting with a letter)";

/// One post (key 1) in the relation world, whose tags and comments have keys of the ID type `id_type`, and whose junction of posts and
/// tags has keys of the ID type `junction`.
async fn world_of(id_type: &str, junction: &str) -> (Services, Fakes) {
    let mut snap = snap(everything());
    for c in &mut snap.collections {
        match c.collection.as_str() {
            "tags" | "comments" => c.id_type = id_type.into(),
            "posts_tags" => c.id_type = junction.into(),
            _ => {}
        }
    }
    snap.link_keys();
    let (s, f) = services(snap);
    let made = s
        .items
        .create("posts", &json!({"title": "One"}), &Caller::anon())
        .await;
    assert_eq!(made, Ok(Key::from(1)));
    (s, f)
}

/// How many reads of targets and of link rows the store was asked for, and how many batches it ran.
fn asked(f: &Fakes) -> (usize, usize, usize) {
    let count = |reads: &std::sync::Mutex<Vec<String>>| reads.lock().map(|r| r.len()).ok();
    (
        count(&f.items.target_reads).unwrap_or(usize::MAX),
        count(&f.items.link_reads).unwrap_or(usize::MAX),
        batches(f),
    )
}

/// The update of `item` with `body`, and a new item with it, are refused at `field` of the collection `at`, whose key must be
/// `described`, and no query is sent.
async fn refused_unread(
    (s, f): (&Services, &Fakes),
    (coll, item): (&str, Key),
    body: &Value,
    (field, at, described): (&str, &str, &str),
) {
    let anon = Caller::anon();
    let changed = s.items.update(coll, item, body, &anon).await;
    let made = s.items.create(coll, body, &anon).await;
    let why = format!("Value for field \"{field}\" in collection \"{at}\" must be {described}.");
    let refused = ApiError::field(field, why);
    assert_eq!(changed, Err(refused.clone()), "update {coll}: {body}");
    assert_eq!(made, Err(refused), "create {coll}: {body}");
    assert_eq!(asked(f), (0, 0, 0), "{coll}: {body}: no query is sent");
}

#[tokio::test]
async fn a_related_key_of_another_kind_is_refused_at_the_field_before_any_query() {
    for (id_type, described, right, wrong) in [
        (
            "number",
            "a whole number",
            json!(1),
            [json!("abc"), json!(UUID)],
        ),
        ("uuid7", "a UUID", json!(UUID), [json!("abc"), json!(7)]),
        ("text", TEXT_KEY, json!("news"), [json!(7), json!(UUID)]),
    ] {
        let (s, f) = world_of(id_type, "number").await;
        for ((field, other), bad) in [("tags", "comments"), ("comments", "tags")]
            .into_iter()
            .flat_map(|fields| wrong.iter().map(move |bad| (fields, bad)))
        {
            for change in [
                json!([bad]),
                json!([{"id": bad}]),
                json!({"link": [bad]}),
                json!({"unlink": [bad]}),
                json!({"update": [{"id": bad}]}),
            ] {
                // The other field asks for reads of its own, and none is sent, whichever of the two is planned first (issue #1087).
                let body = json!({ field: change, other: [right] });
                let why = (field, "posts", described);
                refused_unread((&s, &f), ("posts", Key::from(1)), &body, why).await;
            }
        }
    }
}

// Closest existing test: the one above. It cannot be extended: its world has no one-to-one, and no item two levels down.
#[tokio::test]
async fn a_wrong_key_of_a_one_to_one_is_refused_in_the_kind_of_its_collection_at_any_depth() {
    for (id_type, described, right) in [
        ("number", "a whole number", json!(1)),
        ("uuid7", "a UUID", json!(UUID)),
        ("text", TEXT_KEY, json!("ada")),
    ] {
        let mut snap = one_to_one_world::snap(
            [
                ("users", "insert"),
                ("users", "update"),
                ("profiles", "insert"),
                ("profiles", "update"),
            ]
            .map(|(coll, privilege)| grant(ANON_ROLE, coll, privilege, "allow"))
            .into(),
        );
        for c in &mut snap.collections {
            c.id_type = id_type.into();
        }
        snap.link_keys();
        let (s, f) = services(snap);
        let key = Key::read_value(&right).unwrap();
        for bad in [json!(true), json!({"x": 1}), json!([1]), json!("a b")] {
            for (coll, field, at, body) in [
                ("users", "profile", "users", json!({"profile": {"id": bad}})),
                ("profiles", "user", "profiles", json!({"user": {"id": bad}})),
                (
                    "users",
                    "user",
                    "profiles",
                    json!({"profile": {"id": right, "user": {"id": bad}}}),
                ),
                (
                    "users",
                    "user",
                    "profiles",
                    json!({"profile": {"bio": "new", "user": {"id": bad}}}),
                ),
            ] {
                refused_unread((&s, &f), (coll, key), &body, (field, at, described)).await;
            }
        }
    }
}

// Closest existing test: `the_caller_needs_the_grants_of_every_write_and_may_only_link_what_they_can_read` in `one_to_one_tests.rs`. It
// cannot be extended: that file is at the size limit, and this holds what the message of a wrong key would tell.
#[tokio::test]
async fn a_wrong_key_says_nothing_of_a_collection_or_field_the_caller_may_not_write() {
    let mut own_columns = grant(ANON_ROLE, "profiles", "update", "allow");
    own_columns.columns = Some(vec!["id".into(), "bio".into()]);
    // Nobody reads the profiles here, so the refused field does not exist for the caller (issue #1377).
    let missing = headla_core::items::unknown::written_field("user", "profiles");
    let words = "Field \"user\" doesn't exist in collection \"profiles\".";
    assert_eq!(missing.to_string(), words);
    let why = "You don't have permission to use field \"user\" in \"profiles\".";
    let no_field = ApiError::unseen::<()>(ApiError::invalid_payload(missing), why).unwrap_err();
    for (profiles, start, why) in [
        (None, json!({"id": 1}), ApiError::Forbidden),
        (None, json!({"bio": "x"}), ApiError::Forbidden),
        (Some(own_columns), json!({"id": 1}), no_field),
    ] {
        let mut grants = vec![grant(ANON_ROLE, "users", "update", "allow")];
        grants.extend(profiles);
        let (s, f) = services(one_to_one_world::snap(grants));
        let mut profile = start;
        profile["user"] = json!({"id": "abc"});
        let body = json!({ "profile": profile });
        let refused = s
            .items
            .update("users", Key::from(1), &body, &Caller::anon())
            .await;
        assert_eq!(refused, Err(why), "{body}");
        assert_eq!(asked(&f), (0, 0, 0), "{body}: no query is sent");
    }
}

#[tokio::test]
async fn a_related_key_of_the_right_kind_links_changes_and_unlinks() {
    // The rows that hold the links are the junction's for tags and the comments themselves for comments, so both kinds of row key and
    // both kinds of target key are read from what is stored (issue #1087).
    for (id_type, junction) in [
        ("number", "number"),
        ("number", "uuid7"),
        ("uuid7", "number"),
        ("uuid7", "uuid7"),
        ("text", "number"),
        ("text", "uuid7"),
    ] {
        let (s, _) = world_of(id_type, junction).await;
        for (field, column) in [("tags", "name"), ("comments", "text")] {
            links_change_and_unlink(&s, id_type, (field, column)).await;
        }
    }
}

/// Link, change, unlink and replace two items of the collection `field` (whose text is in `column`) through the field of post 1.
async fn links_change_and_unlink(s: &Services, id_type: &str, (field, column): (&str, &str)) {
    let (anon, post) = (Caller::anon(), Key::from(1));
    let mut keys: Vec<Value> = vec![];
    for name in ["news", "rust"] {
        let mut item = json!({ column: name });
        if id_type == "text" {
            item["id"] = json!(name);
        }
        let made = s.items.create(field, &item, &anon).await;
        keys.extend(made.map(Key::to_value));
    }
    assert_eq!(keys.len(), 2, "{id_type}: two items of {field} to link");
    for (change, names) in [
        (json!([keys[0]]), vec!["news"]),
        (json!({"link": [keys[1]]}), vec!["news", "rust"]),
        (
            json!({"update": [{"id": keys[0], column: "press"}]}),
            vec!["press", "rust"],
        ),
        (json!({"unlink": [keys[0]]}), vec!["rust"]),
        (json!([keys[0]]), vec!["press"]),
        (json!([]), vec![]),
    ] {
        let body = json!({ field: change });
        let done = s.items.update("posts", post, &body, &anon).await;
        assert_eq!(done, Ok(()), "{id_type}: {body}");
        let mut now = linked_values(s, post, field, column).await;
        now.sort_unstable();
        assert_eq!(now, names, "{id_type}: {body}");
    }
}

// Closest existing test: `too_many_items_in_one_field_are_refused` in `relation_writes_tests.rs`. It cannot be extended: that file is at
// the size limit, and this holds that the size is looked at before the items are.
#[tokio::test]
async fn too_many_items_in_one_field_are_refused_before_any_of_them_is_checked() {
    let (s, f) = world_of("uuid7", "number").await;
    let (wrong_key, wrong_field) = (json!({"id": "abc"}), json!({"no_such_field": 1}));
    let shapes = [
        (None, &wrong_key),
        (None, &wrong_field),
        (Some("create"), &wrong_field),
        (Some("update"), &wrong_key),
    ];
    let most = ApiError::field("comments", "At most 1000 items can be changed at once.");
    for (change, item) in shapes {
        let body = |n: usize| {
            let list = json!(vec![item.clone(); n]);
            json!({ "comments": change.map_or(list.clone(), |name| json!({ name: list })) })
        };
        for (n, too_many) in [(1000, false), (1001, true)] {
            let done = (s.items)
                .update("posts", Key::from(1), &body(n), &Caller::anon())
                .await;
            // One item fewer is let through to the check of the items, which refuses the item itself.
            assert!(done.is_err());
            assert_eq!(done == Err(most.clone()), too_many, "{n} of {item}");
        }
    }
    assert_eq!(asked(&f), (0, 0, 0), "no query is sent");
}

// Closest existing test: the one above. It cannot be extended: its world has no list inside a list.
#[tokio::test]
async fn too_many_items_in_all_are_refused_before_the_last_of_them_is_checked() {
    let mut snap = snap(everything());
    let relation = |kind: &str, name: &str| {
        let found = headla_core::model::relations::kind(kind);
        found.map(|k| k.define(name, "comments")).unwrap()
    };
    let mut replies = relation("o2m", "replies");
    replies.related_field = Some("parent".into());
    let comments = snap
        .collections
        .iter_mut()
        .find(|c| c.collection == "comments");
    comments
        .unwrap()
        .fields
        .extend([relation("m2o", "parent"), replies]);
    snap.link_keys();
    let (s, f) = services(snap);
    // The post, five comments and their replies: 5000 items with 4994 replies.
    let post = |replies: usize, last: Value| {
        let mut left = vec![json!({"text": "reply"}); replies - 1];
        left.push(last);
        let comments: Vec<Value> = left.chunks(1000).map(|r| json!({ "replies": r })).collect();
        assert_eq!(comments.len(), 5);
        json!({ "comments": comments })
    };
    let anon = Caller::anon();
    let wrong = post(4995, json!({"no_such_field": 1}));
    let refused = s.items.create("posts", &wrong, &anon).await;
    let most = ApiError::invalid_payload("One request can make at most 5000 changes.");
    assert_eq!(refused, Err(most));
    assert_eq!(asked(&f), (0, 0, 0), "no query is sent");
    let made = s
        .items
        .create("posts", &post(4994, json!({"text": "last"})), &anon)
        .await;
    assert_eq!(made, Ok(Key::from(1)));
}
