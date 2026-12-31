//! The judgements of the control check, on what a page could show (issue #270): above all, a control that drops or changes text that
//! is not a value fails the invalid-input check.

use super::*;
use serde_json::json;

fn seen(held: &str, marked: bool, message: &str) -> Seen {
    Seen {
        held: held.into(),
        marked,
        message: message.into(),
    }
}

#[test]
fn invalid_text_has_to_stay_marked_with_a_message() {
    assert!(kept_invalid("25:00", &seen("25:00", true, "Type a time, for example 14:45")).is_ok());
}

#[test]
fn a_control_that_drops_invalid_text_fails() {
    let e = kept_invalid("25:00", &seen("", false, "")).unwrap_err();
    assert_eq!(e, Fault::Dropped("25:00".into()));
    let e = e.to_string();
    assert!(e.contains("dropped"), "{e}");
}

#[test]
fn a_control_that_changes_invalid_text_fails() {
    let e = kept_invalid("25:00", &seen("01:00", false, "")).unwrap_err().to_string();
    assert!(e.contains("changed"), "{e}");
}

#[test]
fn invalid_text_with_no_mark_or_no_message_fails() {
    let fault = |marked, message| kept_invalid("#12", &seen("#12", marked, message)).unwrap_err();
    let (unmarked, silent) = (fault(false, "Type a colour"), fault(true, "  "));
    assert_eq!((&unmarked, &silent), (&Fault::Unmarked("#12".into()), &Fault::Silent("#12".into())));
    assert!(unmarked.to_string().contains("not marked") && silent.to_string().contains("no message"));
}

#[test]
fn shown_text_is_one_of_the_forms() {
    assert!(shown_matches("2026-11-28|11/28/2026", "11/28/2026"));
    assert!(shown_matches("Green Blue", "Green\n  Blue"));
    assert!(!shown_matches("14:45", "00:0014:45"));
    assert!(shown_matches("", ""));
    assert!(!shown_matches("", "x"));
}

#[test]
fn a_star_stands_for_any_text_in_what_is_stored() {
    assert!(stored_matches("\"*T09:30:00*\"", &json!("2026-12-05T09:30:00Z")));
    assert!(!stored_matches("\"*T09:30:00*\"", &json!("2026-12-05T09:31:00Z")));
    assert!(stored_matches("[\"one\", \"two\"]", &json!(["one", "two"])));
    assert!(!stored_matches("[\"one\"]", &json!(["one", "two"])));
    let either = "[\"one\", \"two\"]|[\"two\", \"one\"]";
    assert!(stored_matches(either, &json!(["one", "two"])) && stored_matches(either, &json!(["two", "one"])));
    assert!(!stored_matches(either, &json!(["two", "two"])));
    assert!(stored_matches("{\"a\": 1}", &json!({"a": 1})));
    assert!(!stored_matches("42", &json!("42")));
    assert!(stored_matches("null", &json!(null)));
}

#[test]
fn a_control_that_shows_one_row_and_saves_the_other_fails() {
    let holds = |shown: &'static str, stored: &'static str, got: &str, held| shown_and_stored(&Sample { acts: &[], shown, stored }, got, &held);
    let either = |got, held| holds("one|two", "\"one\"|\"two\"", got, held);
    assert!(either("one", json!("one")) && either("two", json!("two")));
    assert!(!either("one", json!("two")) && !either("two", json!("one")) && !either("three", json!("one")));
    let day = |got, held| holds("2026-12-01|12/01/2026", "\"2026-12-01*\"", got, held);
    assert!(day("12/01/2026", json!("2026-12-01T00:00:00Z")));
    assert!(!day("12/01/2026", json!(null)) && !day("", json!("2026-12-01T00:00:00Z")));
}

#[test]
fn related_rows_are_read_by_their_names() {
    assert_eq!(by_name(&json!({"id": 3, "name": "one"})), json!("one"));
    assert_eq!(by_name(&json!([{"name": "one"}, {"name": "two"}])), json!(["one", "two"]));
    assert_eq!(by_name(&json!({"filename": "one.png"})), json!("one.png"));
    assert_eq!(by_name(&json!(["rust"])), json!(["rust"]));
    assert_eq!(by_name(&json!({"a": 1})), json!({"a": 1}));
}

#[test]
fn the_feel_has_a_budget() {
    let feel = |worst_ms, drag_ms, shift| feel_within(&Feel { worst_ms, inputs: 1, drag_ms, shift });
    assert!(feel(40.0, None, 0.0).is_ok());
    assert!(feel(PAINT_BUDGET_MS, Some(PAINT_BUDGET_MS), SHIFT_BUDGET).is_ok(), "the budget itself is within it");
    assert!(feel(400.0, None, 0.0).unwrap_err().contains("400"));
    assert!(feel(10.0, None, 0.3).unwrap_err().contains("0.30"));
    let slow = feel(10.0, Some(1000.0), 0.0).unwrap_err();
    assert!(slow.contains("drag") && slow.contains("1000"), "a drag that takes a second a move: {slow}");
}
