//! Tests of the variable registry: what each variable is, how a value names one, and the list an error shows.
//!
//! Closest test: `every_operator_of_the_filter_language_is_registered_once` in `items/filter/operators/registry_tests.rs`. It
//! cannot be extended: the variables are a registry of their own.

use super::*;
use serde_json::json;

#[test]
fn each_variable_says_what_it_is() {
    let all: Vec<_> = shared()
        .all()
        .iter()
        .map(|v| {
            (
                v.id(),
                v.label(),
                v.kind(),
                v.is_about_the_signed_in_person(),
            )
        })
        .collect();
    use VariableKind::{List, One};
    assert_eq!(
        all,
        [
            ("auth.uid", "the signed-in person", One, true),
            ("auth.person", "a field of the signed-in person", One, true),
            ("auth.role", "the role of the caller", One, false),
            ("auth.roles", "the roles of the caller", List, false),
            ("now", "now", One, false),
            ("today", "the start of today", One, false),
        ]
    );
    // Only `auth.person` also fails `_neq` while it has no value (issue #1138).
    let all = shared().all().iter();
    let strict = all.filter(|v| v.matches_nothing_when_empty());
    assert_eq!(strict.map(|v| v.id()).collect::<Vec<_>>(), ["auth.person"]);
    // The answers of a read that names one of these are not kept in the cache (issue #1166).
    let all = shared().all().iter();
    let moving = all.filter(|v| v.moves_with_time());
    assert_eq!(moving.map(|v| v.id()).collect::<Vec<_>>(), ["now", "today"]);
    assert!(shared().duplicate_ids().is_empty());
    assert_eq!(
        listed(),
        "auth.uid, auth.person, auth.role, auth.roles, now or today"
    );
}

#[test]
fn a_value_names_a_variable_only_with_its_id_and_the_keys_it_declares() {
    let named = |v: Value| variable_of(&v).map(|v| v.id());
    for id in shared().ids().filter(|id| *id != "auth.person") {
        assert_eq!(named(json!({"_fn": id})), Some(id));
        assert_eq!(named(json!({"_fn": id, "x": 1})), None, "{id}");
        assert_eq!(named(json!({"_fn": id, "field": "email"})), None, "{id}");
    }
    // `auth.person` (issue #1138) needs its one key, with a field of the fixed list.
    for field in ["email", "first_name", "last_name"] {
        let call = json!({"_fn": "auth.person", "field": field});
        assert_eq!(named(call), Some("auth.person"), "{field}");
    }
    for call in [
        json!({"_fn": "auth.person"}),
        json!({"_fn": "auth.person", "x": "email"}),
        json!({"_fn": "auth.person", "field": "password"}),
        json!({"_fn": "auth.person", "field": ["email"]}),
        json!({"_fn": "auth.person", "field": "email", "x": 1}),
    ] {
        assert_eq!(named(call.clone()), None, "{call}");
    }
    for other in [
        json!({"_fn": "pg_sleep"}),
        json!({"_fn": 1}),
        json!({"x": "now"}),
        json!({}),
        json!("now"),
        json!(["now"]),
    ] {
        assert_eq!(named(other.clone()), None, "{other}");
    }
    // Why each is refused: what a known variable takes, else the names there are (issue #1166).
    for (call, why) in [
        (
            json!({"_fn": "auth.uid", "x": 1}),
            "auth.uid takes no other key.",
        ),
        (
            json!({"_fn": "now", "offset": "-7w"}),
            "now takes \"offset\" in minutes, hours or days, such as \"30m\", \"+2h\" or \"-7d\", and no other key.",
        ),
        (
            json!({"_fn": "today", "offset": "-1h"}),
            "today takes \"offset\" in whole days, such as \"-1d\", and no other key.",
        ),
        (
            json!({"_fn": "auth.person"}),
            "auth.person takes \"field\" (email, first_name or last_name) and no other key.",
        ),
        (
            json!({"_fn": "pg_sleep"}),
            "Unknown function; use auth.uid, auth.person, auth.role, auth.roles, now or today.",
        ),
    ] {
        assert_eq!(refusal_of(&call), why, "{call}");
    }
}

// The closest test is `a_value_names_a_variable_only_with_its_id_and_the_keys_it_declares` above, which gives every variable a key it
// does not declare; the values a declared key takes are a rule of the one variable (issue #1137).
#[test]
fn today_takes_an_offset_in_whole_days_and_nothing_else() {
    let days = |offset: Value| {
        let call = json!({"_fn": "today", "offset": offset});
        variable_of(&call).map(|v| (v.id(), today::offset_days(&call)))
    };
    for (offset, n) in [
        ("-1d", -1),
        ("+2d", 2),
        ("30d", 30),
        ("0d", 0),
        ("-99999d", -99_999),
    ] {
        assert_eq!(days(json!(offset)), Some(("today", Some(n))), "{offset}");
    }
    for bad in [
        json!(""),
        json!("d"),
        json!("-d"),
        json!("7"),
        json!("-1h"),
        json!("30m"),
        json!("1.5d"),
        json!("--1d"),
        json!("+-1d"),
        json!("-1d "),
        json!("1dd"),
        json!("١d"),
        json!("100000d"),
        json!(-1),
        json!(null),
        json!({"d": 1}),
    ] {
        assert_eq!(days(bad.clone()), None, "{bad}");
    }
    let with_more = json!({"_fn": "today", "offset": "-1d", "x": 1});
    assert!(variable_of(&with_more).is_none());
    assert_eq!(today::offset_days(&json!({"_fn": "today"})), None);
}

/// The offset `now` reads from the key `offset`; None when the call names no variable.
fn moved(offset: &Value) -> Option<now::Offset> {
    let call = json!({"_fn": "now", "offset": offset});
    let variable = variable_of(&call)?;
    assert_eq!(variable.id(), "now");
    now::offset_of(&call)
}

// The closest test is `today_takes_an_offset_in_whole_days_and_nothing_else` above; `now` also takes hours and minutes (issue #1136).
#[test]
fn an_offset_parses() {
    use now::Unit::{Days, Hours, Minutes};
    for (offset, amount, unit) in [
        ("-7d", -7, Days),
        ("+2h", 2, Hours),
        ("30m", 30, Minutes),
        ("0d", 0, Days),
        ("-99999m", -99_999, Minutes),
    ] {
        let expected = now::Offset { amount, unit };
        assert_eq!(moved(&json!(offset)), Some(expected), "{offset}");
    }
    assert_eq!(now::offset_of(&json!({"_fn": "now"})), None);
}

// The closest test is `an_offset_parses` above, which holds what is read; this is the list of what never is (issue #1136).
#[test]
fn a_bad_offset_is_refused() {
    for bad in [
        json!(""),
        json!("7"),
        json!("d"),
        json!("-"),
        json!("-7w"),
        json!("-7D"),
        json!("1.5d"),
        json!("--1d"),
        json!("+-1d"),
        json!(" 1d"),
        json!("1d "),
        json!("1h30m"),
        json!("٣d"),
        json!("7é"),
        json!("100000d"),
        json!(-7),
        json!(null),
        json!(["-7d"]),
        json!({"d": -7}),
    ] {
        assert_eq!(moved(&bad), None, "{bad}");
    }
    let with_more = json!({"_fn": "now", "offset": "-7d", "x": 1});
    assert!(variable_of(&with_more).is_none());
}

/// The example of a variable is a filter `{field: {operator: call}}` whose call names that variable and no other (issue #1262).
#[test]
fn the_example_of_each_variable_names_that_variable() {
    for variable in shared().all() {
        let filter: Value = serde_json::from_str(variable.example()).unwrap_or_default();
        let call = filter
            .as_object()
            .and_then(|field| field.values().next())
            .and_then(|operator| operator.as_object()?.values().next());
        let named = call.and_then(variable_of).map(|v| v.id());
        assert_eq!(named, Some(variable.id()), "{}", variable.example());
    }
}
