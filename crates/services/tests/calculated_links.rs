//! Formulas and form rules of an item that is written through a relation (issue #1038), against real PostgreSQL: a move to another
//! owner through the owner's field, an owner written with the item, and a link through a junction.
//!
//! New file: the closest is `calculated_fields.rs`, which writes one item on its own; with these tests it would be over 300 lines.

mod sums_common;

use headla_core::{FieldType, Key, Query};
use headla_testkit::with_env;
use serde_json::{json, Value};
use sums_common::owners::{c_reads_the_owner, change, owned, refused_at, rule};
use sums_common::{add, field, get};

// Closest test: `a_new_item_gets_its_calculated_value_whatever_the_client_sent` in `calculated_fields.rs`; it writes one item and has no relation.
/// Issue #1038: an item whose owner changes through the owner's one-to-many field is worked out with the key it gets.
#[tokio::test]
async fn an_item_moved_through_its_owner_is_worked_out_again() {
    with_env(true, |env| async move {
        let sys = owned(&env, "o2m").await;
        c_reads_the_owner(&env, &sys).await;
        let items = &env.services.items;
        let id = add(&env, &json!({"a": 3}), &sys).await;
        // Both owners are there first, so the key of the item and the key of its owner differ.
        for name in ["one", "two"] {
            let made = items.create("owners", &json!({ "name": name }), &sys).await;
            made.unwrap();
        }
        for (sums, c, owner) in [(json!([id]), 23, json!(2)), (json!([]), 3, json!(null))] {
            let set = json!({ "sums": sums });
            let done = items.update("owners", Key::Number(2), &set, &sys).await;
            done.unwrap();
            let now = json!({"c": c, "owner": owner});
            assert_eq!(get(&env, id, "c,owner").await, now, "{set}");
        }
        // The owner is made by the same request: its key is known only when the request runs.
        let new = json!({"sums": [id]});
        items.create("owners", &new, &sys).await.unwrap();
        let now = json!({"c": 33, "owner": 3});
        assert_eq!(get(&env, id, "c,owner").await, now, "a new owner");
    })
    .await;
}

// Closest test: the one above; it moves an item that is there, and with new items it was over 50 lines.
/// Issue #1038: an item made through its owner's one-to-many field is worked out with the key of that owner.
#[tokio::test]
async fn an_item_made_through_its_owner_is_worked_out_with_the_owners_key() {
    with_env(true, |env| async move {
        let sys = owned(&env, "o2m").await;
        c_reads_the_owner(&env, &sys).await;
        let items = &env.services.items;
        for name in ["one", "two"] {
            let made = items.create("owners", &json!({ "name": name }), &sys).await;
            made.unwrap();
        }
        // A new item of an owner that is there.
        let new = json!({"sums": [{"a": 4}]});
        let done = items.update("owners", Key::Number(2), &new, &sys).await;
        done.unwrap();
        let now = json!({"c": 24, "owner": 2});
        assert_eq!(get(&env, Key::Number(1), "c,owner").await, now);
        // A new item of an owner that the same request makes.
        let both = json!({"sums": [{"a": 5}]});
        items.create("owners", &both, &sys).await.unwrap();
        let now = json!({"c": 35, "owner": 3});
        assert_eq!(get(&env, Key::Number(2), "c,owner").await, now);
    })
    .await;
}

// Closest test: the one above; its items are only made, and with items that are changed and linked it would be over 50 lines.
/// Issue #1344: an item that is changed and linked in one request is written once, so its rules judge the values it ends with, as they
/// do when the request names the item itself.
#[tokio::test]
async fn an_item_changed_and_linked_in_one_request_is_judged_on_its_final_values() {
    with_env(true, |env| async move {
        let sys = owned(&env, "o2m").await;
        c_reads_the_owner(&env, &sys).await;
        let items = &env.services.items;
        let one = items.create("owners", &json!({"name": "one"}), &sys).await;
        let one = one.unwrap();
        for action in ["readonly", "required"] {
            // It does not hold for an item with an `a` of 0. A lock is judged on the item as stored, a required value on what is written.
            change(&env, ("sums", "owner"), rule(action, "a > 1"), &sys).await;
            let set = json!({"a": 3, "owner": one});
            let alone = add(&env, &json!({"a": 0}), &sys).await;
            items.update("sums", alone, &set, &sys).await.unwrap();
            let id = add(&env, &json!({"a": 0}), &sys).await;
            let linked = json!({"update": [{"id": id, "a": 3}], "link": [id]});
            let linked = json!({ "sums": linked });
            items.update("owners", one, &linked, &sys).await.unwrap();
            let now = get(&env, alone, "a,c,owner").await;
            assert_eq!(get(&env, id, "a,c,owner").await, now, "{action}");
            // A list names the whole set, and its owner is made by the same request.
            let id = add(&env, &json!({"a": 0}), &sys).await;
            let new = json!({"sums": [{"id": id, "a": 3}]});
            let new = items.create("owners", &new, &sys).await.unwrap();
            let read = get(&env, id, "a,owner").await;
            assert_eq!(read, json!({"a": 3, "owner": new}), "{action}");
        }
    })
    .await;
}

// Closest test: the one above; it asserts what a move writes, and this one what stops a move, with rules that would stop those.
/// Issue #1038: the rules of the linked item decide a move through its owner, and a refusal undoes the whole request.
#[tokio::test]
async fn the_rules_of_an_item_apply_when_its_owner_moves_it() {
    with_env(true, |env| async move {
        let sys = owned(&env, "o2m").await;
        let items = &env.services.items;
        let id = add(&env, &json!({"a": 3}), &sys).await;
        let one = json!({"name": "one", "sums": [id]});
        let one = items.create("owners", &one, &sys).await.unwrap();
        let owner = ("sums", "owner");

        change(&env, owner, rule("required", "a > 1"), &sys).await;
        let emptied = json!({"name": "changed", "sums": []});
        let done = items.update("owners", one, &emptied, &sys).await;
        assert_eq!(refused_at(done), "owner", "a required key is not emptied");
        change(&env, owner, rule("readonly", "a > 1"), &sys).await;
        let taken = json!({"name": "two", "sums": [id]});
        let done = items.create("owners", &taken, &sys).await;
        assert_eq!(refused_at(done), "owner", "a locked key does not move");

        assert_eq!(get(&env, id, "owner").await, json!({"owner": 1}));
        let q = Query::default();
        let (left, _) = items.list("owners", &q, &sys).await.unwrap();
        assert_eq!(left.as_array().map(Vec::len), Some(1), "no second owner");
        assert_eq!(left[0]["name"], json!("one"), "the name went back too");
    })
    .await;
}

// Closest test: `an_item_moved_through_its_owner_is_worked_out_again` above; there the owner holds no key, here the item writes its own.
/// Issue #1038: an item that writes its one-to-one owner in the same request is worked out with the owner's key, not a stand-in.
#[tokio::test]
async fn an_item_that_writes_its_owner_too_is_worked_out_with_the_real_key() {
    with_env(true, |env| async move {
        let sys = owned(&env, "o2o").await;
        c_reads_the_owner(&env, &sys).await;
        let items = &env.services.items;
        let id = add(&env, &json!({"a": 3}), &sys).await;
        let made = json!({"owner": {"name": "one"}});
        items.update("sums", id, &made, &sys).await.unwrap();
        assert_eq!(get(&env, id, "c").await["c"], json!(13), "a new owner");
        // The same owner is no change of a locked key.
        change(&env, ("sums", "owner"), rule("readonly", "a > 1"), &sys).await;
        let same = json!({"a": 4, "owner": {"id": 1, "name": "uno"}});
        items.update("sums", id, &same, &sys).await.unwrap();
        assert_eq!(get(&env, id, "c").await["c"], json!(14), "the same owner");
        // Both are new.
        let id = add(&env, &json!({"a": 5, "owner": {"name": "two"}}), &sys).await;
        assert_eq!(get(&env, id, "c").await["c"], json!(25), "both are new");
    })
    .await;
}

// Closest test: `the_rules_of_an_item_apply_when_its_owner_moves_it` above; a many-to-many moves no key, it makes a row of the junction.
/// Issue #1038: a link made through a many-to-many is a new item of the junction, with its formulas and rules.
#[tokio::test]
async fn a_link_through_a_junction_runs_the_formulas_and_rules_of_the_junction() {
    with_env(true, |env| async move {
        let sys = owned(&env, "m2m").await;
        let items = &env.services.items;
        let twice = field("twice", FieldType::Integer, Some("sums_id * 2"));
        let schema = &env.services.schema;
        schema
            .create_field("owners_sums", twice, &sys)
            .await
            .unwrap();
        add(&env, &json!({"a": 1}), &sys).await;
        let id = add(&env, &json!({"a": 3}), &sys).await;
        let one = json!({"name": "one", "sums": [id]});
        let one = items.create("owners", &one, &sys).await.unwrap();
        let q = Query::default();
        let (links, _) = items.list("owners_sums", &q, &sys).await.unwrap();
        assert_eq!(links[0]["twice"], json!(4), "{links}");

        change(
            &env,
            ("owners_sums", "sums_id"),
            rule("valid", "sums_id > 1"),
            &sys,
        )
        .await;
        let both = json!({"sums": [1, 2]});
        let done = items.update("owners", one, &both, &sys).await;
        assert_eq!(refused_at(done), "sums_id");
    })
    .await;
}

// Closest test: `a_link_through_a_junction_runs_the_formulas_and_rules_of_the_junction` above; its keys are there before the request, and
// with these cases it would be over 50 lines.
/// Issue #1038: a link to an item that the same request makes is worked out with the real keys, on both sides of the junction.
#[tokio::test]
async fn a_link_to_an_item_of_the_same_request_is_worked_out_with_its_real_key() {
    with_env(true, |env| async move {
        let sys = owned(&env, "m2m").await;
        let items = &env.services.items;
        let pair = field("pair", FieldType::Integer, Some("owners_id * 10 + sums_id"));
        let schema = &env.services.schema;
        schema
            .create_field("owners_sums", pair, &sys)
            .await
            .unwrap();
        // A stand-in for a number key is 0, which this rule refuses.
        let junction = ("owners_sums", "owners_id");
        change(&env, junction, rule("valid", "owners_id > 0"), &sys).await;
        for a in [1, 2] {
            add(&env, &json!({ "a": a }), &sys).await;
        }
        // A new owner of an item that is there, then a new item of that owner, then both new.
        let one = json!({"name": "one", "sums": [2]});
        let one = items.create("owners", &one, &sys).await.unwrap();
        let more = json!({"sums": {"create": [{"a": 3}]}});
        items.update("owners", one, &more, &sys).await.unwrap();
        let two = json!({"name": "two", "sums": [{"a": 4}]});
        items.create("owners", &two, &sys).await.unwrap();

        let q = Query::default();
        let (links, _) = items.list("owners_sums", &q, &sys).await.unwrap();
        let pairs = links.as_array().into_iter().flatten().map(|l| &l["pair"]);
        let mut pairs: Vec<i64> = pairs.filter_map(Value::as_i64).collect();
        pairs.sort_unstable();
        assert_eq!(pairs, [12, 13, 24], "{links}");
    })
    .await;
}
