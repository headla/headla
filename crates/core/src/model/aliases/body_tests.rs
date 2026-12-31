//! Old keys in every form a write has (issue #1604). The model is that of `aliases_tests.rs`: `title` of `articles` was `name`, `handle` of
//! `people` was `nick`, and `coauthors` is a list of people.

use super::super::sight::Use;
use super::super::tests::{snap, NOW};
use super::super::{read as read_for, translate};
use crate::access::privileges::{INSERT, UPDATE};
use serde_json::{json, Value};
use std::cell::RefCell;

/// The body as it is given on, and the uses the caller was asked about for the fields that had an old key. `action`, a word of a schedule, is
/// a second old key of `title`.
fn read(single: bool, (method, path): (&str, &str), body: &Value) -> (Value, Vec<Use>) {
    let mut model = snap();
    model.collections[0].is_single = single;
    let mut second = model.aliases[2].clone();
    second.old_key = "action".into();
    model.aliases.push(second);
    let asked = RefCell::new(vec![]);
    let may = |makes: Use, _: &str, field: Option<&str>| {
        if field.is_some_and(|f| f == "title" || f == "handle") {
            asked.borrow_mut().push(makes);
        }
        true
    };
    let read = translate(&model, (method, path, None, Some(body)), NOW, &may);
    let now = read.and_then(|t| t.body).unwrap_or_else(|| body.clone());
    (now, asked.into_inner())
}

// Closest tests: `the_keys_of_a_write_read_the_old_field_keys_and_the_values_stay` (`aliases_tests.rs`) and
// `a_key_is_read_for_the_privilege_the_request_needs` (`sight_tests.rs`). Each holds one half (the keys, the privileges), and both are at the
// length limit of a function; here a form is right only when both are.
#[test]
fn an_object_of_changes_reads_the_items_it_makes_and_changes() {
    let update = ("PATCH", "/items/articles/7");
    // What an item says of its `id` does not count here: `create` makes it and `update` changes it.
    let body = json!({"coauthors": {
        "create": [{"nick": "a", "mentor": {"nick": "m"}}, {"id": 4, "nick": "b"}],
        "update": [{"id": 1, "nick": "c"}, {"nick": "d"}],
        "link": [2, "nick"],
        "unlink": [{"nick": "e"}],
    }});
    let want = json!({"coauthors": {
        "create": [{"handle": "a", "mentor": {"handle": "m"}}, {"id": 4, "handle": "b"}],
        "update": [{"id": 1, "handle": "c"}, {"handle": "d"}],
        "link": [2, "nick"],
        "unlink": [{"nick": "e"}],
    }});
    let (now, mut asked) = read(false, update, &body);
    assert_eq!(now, want);
    asked.sort_by_key(|makes| *makes == Use::Write(UPDATE));
    let needed = [INSERT, INSERT, INSERT, UPDATE, UPDATE].map(Use::Write);
    assert_eq!(asked, needed);
    // A relation to one item holds the item itself, whose fields may have any name.
    let one = json!({"author": {"create": [{"nick": "a"}], "nick": "b"}});
    let want = json!({"author": {"create": [{"nick": "a"}], "handle": "b"}});
    assert_eq!(read(false, update, &one), (want, vec![Use::Write(INSERT)]));
}

/// A body with an old key of its own and, under `word`, an item with an old key and a changed author.
fn holding(word: &str, [own, title, handle]: [&str; 3]) -> Value {
    json!({own: "x", word: {title: "n", "author": {"id": 1, handle: "a"}}})
}

// Closest tests: as above; here the address decides where in the body the fields stand.
#[test]
fn the_fields_a_body_holds_under_a_word_of_the_route_are_read() {
    for (path, method, word) in [
        ("/items/articles", "PATCH", "data"),
        ("/items/posts", "PATCH", "data"),
        ("/items/articles/7/schedules", "POST", "changes"),
    ] {
        let sent = holding(word, ["name", "name", "nick"]);
        let want = holding(word, ["name", "title", "handle"]);
        let found = read(false, (method, path), &sent);
        let asked = vec![Use::Write(UPDATE); 2];
        assert_eq!(found, (want, asked), "{method} {path}");
    }
    // The other form of a batch is a list of items.
    let list = json!([{"id": 1, "name": "n"}, {"id": 2, "data": {"name": "n"}}]);
    let want = json!([{"id": 1, "title": "n"}, {"id": 2, "data": {"name": "n"}}]);
    let found = read(false, ("PATCH", "/items/articles"), &list);
    assert_eq!(found, (want, vec![Use::Write(UPDATE)]));
}

// Closest test: the one above, at the length limit of a function; there the word that holds the fields is in the body, here it is missing.
#[test]
fn a_body_without_the_word_that_holds_its_fields_stays_as_it_was_sent() {
    let schedule = ("POST", "/items/articles/7/schedules");
    let at = "2027-01-01T10:00:00Z";
    for (request, body) in [
        (schedule, json!({"action": "publish", "run_at": at})),
        (schedule, json!([{"action": "publish", "run_at": at}])),
        (("POST", "/items/articles/7/publish"), json!({"name": 3})),
        (
            ("PATCH", "/items/articles"),
            json!({"keys": [1], "action": "x"}),
        ),
        (("PATCH", "/items/articles"), json!({"name": "x"})),
    ] {
        assert_eq!(read(false, request, &body), (body, vec![]), "{request:?}");
    }
    // The word of the schedule stays also beside the fields.
    let sent = json!({"action": "change", "run_at": at, "changes": {"action": "n"}});
    let want = json!({"action": "change", "run_at": at, "changes": {"title": "n"}});
    let found = read(false, schedule, &sent);
    assert_eq!(found, (want, vec![Use::Write(UPDATE)]));
}

// Closest test: the one before the last; on these routes the body is the item, and the same words are fields like any other.
#[test]
fn a_word_that_holds_the_fields_on_another_route_is_a_field_here() {
    let update = Use::Write(UPDATE);
    for (single, path, method, word, makes) in [
        (true, "/items/articles", "PATCH", "data", update),
        (false, "/items/articles/7", "PATCH", "data", update),
        (false, "/items/articles", "POST", "data", Use::Write(INSERT)),
        (false, "/items/articles/7/draft", "PATCH", "changes", update),
    ] {
        let sent = holding(word, ["name", "name", "nick"]);
        let want = holding(word, ["title", "name", "nick"]);
        let found = read(single, (method, path), &sent);
        assert_eq!(found, (want, vec![makes]), "{method} {path}");
    }
}

// Closest test: `a_hidden_field_keeps_its_old_key_and_the_others_are_read` (`sight_tests.rs`), whose caller may not use a field in any part of
// the body; here one item may use the old key and the next may not.
#[test]
fn an_old_key_refused_in_one_item_is_noted_although_another_item_used_it() {
    let model = snap();
    let body =
        json!({"coauthors": [{"nick": "new"}, {"id": 1, "nick": "a"}, {"id": 2, "nick": "b"}]});
    let request = ("PATCH", "/items/articles/7", None, Some(&body));
    let found = |hidden: Option<Use>| {
        let may = |makes: Use, _: &str, field: Option<&str>| {
            field != Some("handle") || Some(makes) != hidden
        };
        let read = read_for(&model, request, NOW, &may);
        let old = |all: &[super::KeyAlias]| -> Vec<String> {
            all.iter().map(|a| a.old_key.clone()).collect()
        };
        let now = read.now.unwrap_or_default();
        (now.body, old(&now.used), old(&read.refused))
    };
    let nick = || vec!["nick".to_string()];
    let part =
        json!({"coauthors": [{"handle": "new"}, {"id": 1, "nick": "a"}, {"id": 2, "nick": "b"}]});
    assert_eq!(
        found(Some(Use::Write(UPDATE))),
        (Some(part), nick(), nick())
    );
    let all = json!({"coauthors": [{"handle": "new"}, {"id": 1, "handle": "a"}, {"id": 2, "handle": "b"}]});
    assert_eq!(found(None), (Some(all), nick(), vec![]));
}

// Closest test: `two_keys_of_one_field_never_become_one` (`walk_tests.rs`), which holds the same rule for a filter: a query, read by another
// function and without the forms a write has.
#[test]
fn the_old_and_the_new_key_of_a_field_in_one_object_of_a_write_stay_two() {
    let item = ("PATCH", "/items/articles/7");
    let batch = ("PATCH", "/items/articles");
    let schedule = ("POST", "/items/articles/7/schedules");
    let both = json!({"nick": "a", "handle": "b"});
    let turned = json!({"handle": "b", "nick": "a"});
    for (request, body) in [
        (item, json!({"name": "a", "title": "b"})),
        (item, json!({"title": "b", "name": "a"})),
        (item, json!({"author": both, "views": 1})),
        (item, json!({"coauthors": [turned]})),
        (
            item,
            json!({"coauthors": {"create": [both], "update": [turned]}}),
        ),
        (batch, json!([{"id": 1, "name": "a", "title": "b"}])),
        (
            batch,
            json!({"keys": [1], "data": {"name": "a", "title": "b"}}),
        ),
        (schedule, json!({"changes": {"title": "b", "name": "a"}})),
    ] {
        assert_eq!(read(false, request, &body).0, body, "{request:?}");
    }
    for (sent, want) in [
        // Two old keys: the first is read, the second stays.
        (
            json!({"action": "a", "name": "b"}),
            json!({"title": "a", "name": "b"}),
        ),
        // One key in two objects is read in both.
        (
            json!({"name": "n", "coauthors": [{"nick": "a"}, {"handle": "b"}]}),
            json!({"title": "n", "coauthors": [{"handle": "a"}, {"handle": "b"}]}),
        ),
    ] {
        assert_eq!(read(false, item, &sent).0, want, "{sent}");
    }
    let list = json!([{"id": 1, "name": "a"}, {"id": 2, "title": "b"}]);
    let want = json!([{"id": 1, "title": "a"}, {"id": 2, "title": "b"}]);
    assert_eq!(read(false, batch, &list).0, want);
}
