//! How a breaking change is let through (a major version, listed, announced) and the shapes of answers, on planted changes.

use headla_arch::compat::policy::{listed, major, problems, Breaking};
use headla_arch::compat::shapes::{all_breaking, breaking, merge, shape_of};
use serde_json::json;

fn change(what: &str, announced: Option<bool>) -> Breaking {
    Breaking::new(what, announced)
}

#[test]
fn a_change_that_is_not_listed_fails_in_any_version() {
    let found = [change("removed route GET /x", Some(true))];
    assert_eq!(problems(&found, &[], "1.2.0", "1.3.0").len(), 1);
    assert_eq!(problems(&found, &[], "1.2.0", "2.0.0").len(), 1);
}

#[test]
fn a_listed_change_waits_for_a_major_version() {
    let found = [change("removed route GET /x", Some(true))];
    let allowed = ["removed route GET /x".to_string()];
    let early = problems(&found, &allowed, "1.2.0", "1.3.0");
    assert_eq!(early.len(), 1);
    assert!(early[0].contains("wait for a major version"));
    assert!(problems(&found, &allowed, "1.2.0", "2.0.0").is_empty());
}

#[test]
fn a_listed_change_that_was_not_announced_fails_even_in_a_major_version() {
    let allowed = [
        "removed route GET /x".to_string(),
        "a field is required".to_string(),
    ];
    let found = [change("removed route GET /x", Some(false))];
    let said = problems(&found, &allowed[..1], "1.0.0", "2.0.0");
    assert!(said[0].contains("was not announced"), "{said:?}");
    // A change that cannot be announced (a field becomes required) needs no announcement.
    let found = [change("a field is required", None)];
    assert!(problems(&found, &allowed[1..], "1.0.0", "2.0.0").is_empty());
}

#[test]
fn a_line_that_lists_nothing_is_a_problem_so_the_list_is_empty_after_a_release() {
    let said = problems(&[], &["removed route GET /x".to_string()], "1.0.0", "2.0.0");
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("remove the line"));
}

#[test]
fn versions_and_the_list_are_read() {
    assert_eq!((major("1.4.2"), major(" 12.0.0\n"), major("x")), (1, 12, 0));
    assert_eq!(
        listed("# why\n\n removed route GET /x \n#x\n"),
        vec!["removed route GET /x"]
    );
}

#[test]
fn the_shape_of_an_answer_is_the_names_and_kinds_of_its_fields() {
    let s = shape_of(
        &json!({"data": [{"id": 1, "name": "a", "tags": []}, {"id": 2, "name": null, "note": "x"}]}),
    );
    let row = &s["fields"]["data"]["items"];
    assert_eq!(row["fields"]["id"]["types"], json!(["number"]));
    assert_eq!(row["fields"]["name"]["types"], json!(["null", "string"]));
    assert!(
        row["fields"]["note"].is_object() && row["fields"]["tags"]["types"] == json!(["array"])
    );
    assert_eq!(
        merge(&shape_of(&json!(1)), &shape_of(&json!("a")))["types"],
        json!(["number", "string"])
    );
}

#[test]
fn a_field_that_is_gone_or_of_another_kind_breaks_and_a_new_field_does_not() {
    let old = shape_of(&json!({"data": {"id": 1, "name": "a", "tags": ["x"]}}));
    let more = shape_of(&json!({"data": {"id": 1, "name": "a", "tags": ["x"], "extra": true}}));
    assert!(breaking(&old, &more, "GET /x").is_empty());
    let less = shape_of(&json!({"data": {"id": 1, "tags": ["x"]}}));
    assert_eq!(
        breaking(&old, &less, "GET /x")[0].what,
        "GET /x.data.name was removed"
    );
    let other = shape_of(&json!({"data": {"id": "1", "name": "a", "tags": ["x"]}}));
    assert_eq!(
        breaking(&old, &other, "GET /x")[0].what,
        "GET /x.data.id: the kind changed from number to string"
    );
    let nullable = shape_of(&json!({"data": {"id": 1, "name": null, "tags": ["x"]}}));
    assert!(breaking(&old, &nullable, "GET /x")[0]
        .what
        .contains("the kind changed"));
    let inside = shape_of(&json!({"data": {"id": 1, "name": "a", "tags": [3]}}));
    assert!(breaking(&old, &inside, "GET /x")[0].what.contains("tags[]"));
}

#[test]
fn a_value_that_was_always_null_may_gain_a_kind() {
    let old = shape_of(&json!({"a": null, "b": []}));
    let new = shape_of(&json!({"a": "now text", "b": [1]}));
    assert!(breaking(&old, &new, "x").is_empty());
}

#[test]
fn every_recorded_answer_is_looked_at_and_one_that_is_missing_is_a_problem() {
    let old = json!({"GET /a": shape_of(&json!({"x": 1})), "GET /b": shape_of(&json!({"y": 1}))});
    let new = json!({"GET /a": shape_of(&json!({"x": 1, "z": 1}))});
    let found = all_breaking(&old, &new);
    assert_eq!(found.len(), 1);
    assert!(found[0].what.starts_with("GET /b:"));
}
