//! Calculated fields and form rules through the API (issue #95): the server works a formula out on every create and update and
//! ignores what the client sent for it, the rules `required`, `readonly`, `set` and `valid` are enforced on the server, a bad
//! formula or rule is refused when the field is saved, and the answers of the data model show them.
//!
//! The closest test is `id_type_is_chosen_and_shown` in `collection_id_types.rs`, which makes a collection through the API the same
//! way; it checks a different option, so these cases are a file of their own.

mod common;

use common::api::ok;
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The answer is an RFC 9457 problem: its content type, and the `type`, `title` and `status` members.
fn is_problem(a: &common::Answer) {
    assert_eq!(a.first("content-type"), "application/problem+json");
    assert_eq!(a.body["status"], a.status, "{:?}", a.body);
    for member in ["type", "title"] {
        assert!(a.body[member].is_string(), "{member}: {:?}", a.body);
    }
}

fn field(name: &str, meta: Value) -> Value {
    json!({"field": name, "type": "float", "meta": meta})
}

/// The key of a made item, as text for a path.
fn id_of(item: &Value) -> String {
    item["id"]
        .as_str()
        .map_or_else(|| item["id"].to_string(), str::to_string)
}

async fn make_collection(s: &Services, admin: &str) {
    let fields = json!([
        field("a", json!({})),
        field("b", json!({})),
        field("total", json!({})),
        // A whole result is a whole number, so an integer field can hold it; `a` and `b` are floats, which the API answers as text.
        json!({"field": "c", "type": "integer", "meta": {"formula": "a + b"}}),
        // A whole number too, given by a rule that reads the formula's value of the same write (issue #1239).
        json!({"field": "fee", "type": "integer", "meta": {"rules": [{"action": "set", "when": "c > 4", "value": "c / 3"}]}}),
        // Its best score, once `a` is over 5: a json field can hold a list, so an empty one makes the formula empty (issue #1300).
        json!({"field": "scores", "type": "json"}),
        field(
            "best",
            json!({"formula": "a > 5 ? max(coalesce(scores, [])) : 0"})
        ),
        field(
            "shipping",
            json!({"rules": [{"action": "set", "when": "total > 100", "value": "0"}]})
        ),
        field(
            "price",
            json!({"rules": [{"action": "readonly", "when": "true"}]})
        ),
        json!({"field": "note", "type": "string", "meta": {"rules": [
            {"action": "required", "when": "total > 500"},
            {"action": "readonly", "when": "a == 99"},
            {"action": "valid", "when": "b >= 0", "message": "b cannot be negative."}
        ]}}),
    ]);
    ok(
        s,
        "POST",
        "/collections",
        admin,
        json!({"collection": "sums", "fields": fields}),
    )
    .await;
}

/// `c = a + b` is stored on create and recalculated on update, whatever the client sends for `c`.
async fn the_server_works_the_formula_out(s: &Services, admin: &str) {
    let made = ok(
        s,
        "POST",
        "/items/sums",
        admin,
        json!({"a": 1, "b": 4, "c": 99}),
    )
    .await;
    let id = id_of(&made);
    let read = ok(s, "GET", &format!("/items/sums/{id}"), admin, Value::Null).await;
    assert_eq!((&read["c"], &read["fee"]), (&json!(5), &json!(2)), "{read}");
    ok(
        s,
        "PATCH",
        &format!("/items/sums/{id}"),
        admin,
        json!({"b": 10, "c": 1}),
    )
    .await;
    let read = ok(s, "GET", &format!("/items/sums/{id}"), admin, Value::Null).await;
    assert_eq!(
        (&read["b"], &read["c"], &read["fee"]),
        (&json!("10"), &json!(11), &json!(4))
    );
    for (scores, best) in [(json!([1, 2]), json!("2")), (Value::Null, Value::Null)] {
        let sent = json!({"a": 6, "scores": scores});
        let changed = ok(s, "PATCH", &format!("/items/sums/{id}"), admin, sent).await;
        assert_eq!(changed["best"], best, "{changed}");
    }
}

/// `set` gives a value, `required` and `valid` refuse with a problem that names the field, `readonly` refuses a change.
async fn the_rules_are_enforced(s: &Services, admin: &str) {
    let big = ok(
        s,
        "POST",
        "/items/sums",
        admin,
        json!({"total": 150, "shipping": 9, "note": "x"}),
    )
    .await;
    let read = ok(
        s,
        "GET",
        &format!("/items/sums/{}", id_of(&big)),
        admin,
        Value::Null,
    )
    .await;
    assert_eq!(read["shipping"], "0", "{read}");
    let huge = send(s, "POST", "/items/sums", Some(admin), json!({"total": 600})).await;
    assert_eq!(
        (huge.status, huge.body["code"].clone()),
        (400, json!("VALIDATION_FAILED")),
        "{:?}",
        huge.body
    );
    assert_eq!(huge.body["errors"][0]["field"], "note");
    is_problem(&huge);
    let negative = send(s, "POST", "/items/sums", Some(admin), json!({"b": -1})).await;
    assert_eq!(negative.status, 400);
    assert_eq!(
        negative.body["errors"][0]["message"],
        "b cannot be negative."
    );
    let locked = ok(
        s,
        "POST",
        "/items/sums",
        admin,
        json!({"a": 99, "note": "first"}),
    )
    .await;
    let uri = format!("/items/sums/{}", id_of(&locked));
    let changed = send(s, "PATCH", &uri, Some(admin), json!({"note": "second"})).await;
    assert_eq!(
        (changed.status, changed.body["errors"][0]["field"].clone()),
        (400, json!("note")),
        "{:?}",
        changed.body
    );
    is_problem(&changed);
    let same = send(s, "PATCH", &uri, Some(admin), json!({"note": "first"})).await;
    assert!(same.status < 300, "{:?}", same.body);
}

/// A formula that does not read, reads an unknown field, adds text to a number or loops is refused when the field is saved.
async fn a_bad_formula_is_refused_when_saved(s: &Services, admin: &str) {
    for (target, formula, why) in [
        ("total", "a +", "cannot be read"),
        ("total", "a + nope", "not a field"),
        ("c", "c + 1", "own field"),
        (
            "b",
            "fee + 1",
            "formulas and rules read each other in a circle",
        ),
        ("total", "[1, 2].all(x, x > 0)", "no loops"),
        ("total", "if(a > 0, 1, upper(a))", "upper needs text"),
    ] {
        let body = json!({"meta": {"formula": formula}});
        let refused = send(
            s,
            "PATCH",
            &format!("/fields/sums/{target}"),
            Some(admin),
            body,
        )
        .await;
        assert_eq!(refused.status, 400, "{formula}: {:?}", refused.body);
        let said = refused.body["errors"][0]["message"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(said.contains(why), "{formula}: {said}");
    }
    let bad_new = json!({"collection": "bad", "fields": [field("x", json!({"formula": "x + y"}))]});
    let refused = send(s, "POST", "/collections", Some(admin), bad_new).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
    let looped = json!([{"field": "p", "type": "float", "meta": {"formula": "q + 1"}},
        {"field": "q", "type": "float", "meta": {"formula": "p + 1"}}]);
    let both = json!({"collection": "bad", "fields": looped});
    assert_eq!(
        send(s, "POST", "/collections", Some(admin), both)
            .await
            .status,
        400
    );
    let bad_rule = json!({"meta": {"rules": [{"action": "explode", "when": "true"}]}});
    assert_eq!(
        send(s, "PATCH", "/fields/sums/total", Some(admin), bad_rule)
            .await
            .status,
        400
    );
    let used = send(s, "DELETE", "/fields/sums/a", Some(admin), Value::Null).await;
    assert_eq!(
        used.status, 400,
        "a field a formula reads cannot be deleted: {:?}",
        used.body
    );
}

/// The data model answers show the formula and the rules, and a change can remove the formula.
async fn the_model_shows_them(s: &Services, admin: &str) {
    let shown = ok(s, "GET", "/fields/sums/c", admin, Value::Null).await;
    assert_eq!(shown["meta"]["formula"], "a + b");
    let note = ok(s, "GET", "/fields/sums/note", admin, Value::Null).await;
    assert_eq!(note["meta"]["rules"][0]["action"], "required");
    let cleared = ok(
        s,
        "PATCH",
        "/fields/sums/c",
        admin,
        json!({"meta": {"formula": null}}),
    )
    .await;
    assert!(cleared["meta"].get("formula").is_none(), "{cleared}");
}

/// Two writes at the same time, one of `a` and one of `b`, leave `c = a + b`: the update reads the row under a lock.
async fn writes_at_the_same_time_do_not_lose_each_other(s: &Services, admin: &str) {
    for round in 0..5 {
        let made = ok(s, "POST", "/items/sums", admin, json!({"a": 1, "b": 1})).await;
        let uri = format!("/items/sums/{}", id_of(&made));
        let (a, b) = (round + 10, round + 20);
        let one = send(s, "PATCH", &uri, Some(admin), json!({"a": a}));
        let two = send(s, "PATCH", &uri, Some(admin), json!({"b": b}));
        let (one, two) = tokio::join!(one, two);
        assert!(
            one.status < 300 && two.status < 300,
            "{:?} {:?}",
            one.body,
            two.body
        );
        let read = ok(s, "GET", &uri, admin, Value::Null).await;
        assert_eq!(read["c"], a + b, "{read}");
    }
}

/// A locked float is stored as text (`"9.5"`): its own value sent back as a number is not a change, another value is.
async fn a_number_for_a_decimal_is_not_a_change(s: &Services, admin: &str) {
    let made = ok(
        s,
        "POST",
        "/items/sums",
        admin,
        json!({"a": 1, "b": 2, "total": 150, "price": 9.5}),
    )
    .await;
    let uri = format!("/items/sums/{}", id_of(&made));
    let again = send(
        s,
        "PATCH",
        &uri,
        Some(admin),
        json!({"price": 9.5, "note": "x"}),
    )
    .await;
    assert!(again.status < 300, "{:?}", again.body);
    let other = send(s, "PATCH", &uri, Some(admin), json!({"price": 9.75})).await;
    assert_eq!(
        (other.status, other.body["errors"][0]["field"].clone()),
        (400, json!("price")),
        "{:?}",
        other.body
    );
}

#[tokio::test]
async fn formulas_and_rules_are_enforced_by_the_server() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        make_collection(&s, &admin).await;
        the_server_works_the_formula_out(&s, &admin).await;
        the_rules_are_enforced(&s, &admin).await;
        a_bad_formula_is_refused_when_saved(&s, &admin).await;
        writes_at_the_same_time_do_not_lose_each_other(&s, &admin).await;
        a_number_for_a_decimal_is_not_a_change(&s, &admin).await;
        the_model_shows_them(&s, &admin).await;
    })
    .await;
}
