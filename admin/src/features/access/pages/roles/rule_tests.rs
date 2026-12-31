//! The rule builder's model: rows to a filter and back, and the rule in words.

use super::*;

fn cond(field: &str, op: Op, value: Val) -> Cond {
    Cond {
        field: field.into(),
        op,
        value,
    }
}

fn text(s: &str) -> Val {
    Val::Text(s.into())
}

#[test]
fn one_row_is_one_field_and_several_are_joined_by_and() {
    let one = [cond("status", Op::IsNot, text("published"))];
    assert_eq!(
        to_filter(&one),
        Ok(json!({"status": {"_neq": "published"}}))
    );
    let two = [
        cond("status", Op::Is, text("draft")),
        cond("author", Op::Is, Val::Me),
    ];
    assert_eq!(
        to_filter(&two),
        Ok(json!({"_and": [
            {"status": {"_eq": "draft"}},
            {"author": {"_eq": {"_fn": "auth.uid"}}}
        ]}))
    );
}

#[test]
fn the_condition_words_are_the_operators_of_headla() {
    let operators: Vec<&str> = Op::ALL.iter().map(|o| o.operator()).collect();
    assert_eq!(
        operators,
        [
            "_eq",
            "_neq",
            "_contains",
            "_is_empty",
            "_not_empty",
            "_lt",
            "_gt"
        ]
    );
    for o in Op::ALL {
        assert_eq!(Op::from_key(o.key()), Some(o));
        assert_eq!(Op::from_operator(o.operator()), Some(o));
    }
    assert_eq!(Op::from_key("nope"), None);
    assert_eq!(Op::from_operator("_not_in"), None);
}

#[test]
fn is_empty_and_is_not_empty_take_no_value() {
    let rows = [
        cond("cover", Op::IsEmpty, text("")),
        cond("title", Op::IsNotEmpty, text("")),
    ];
    assert_eq!(
        to_filter(&rows),
        Ok(json!({"_and": [
            {"cover": {"_is_empty": true}},
            {"title": {"_not_empty": true}}
        ]}))
    );
    assert!(!Op::IsEmpty.needs_value() && Op::Is.needs_value());
}

#[test]
fn a_number_after_before_or_after_is_a_number_and_elsewhere_it_stays_text() {
    let after = [cond("views", Op::After, text("100"))];
    assert_eq!(to_filter(&after), Ok(json!({"views": {"_gt": 100}})));
    let is = [cond("code", Op::Is, text("100"))];
    assert_eq!(to_filter(&is), Ok(json!({"code": {"_eq": "100"}})));
    let date = [cond("published_at", Op::Before, text("2026-01-01"))];
    assert_eq!(
        to_filter(&date),
        Ok(json!({"published_at": {"_lt": "2026-01-01"}}))
    );
}

#[test]
fn what_is_missing_from_a_row_is_said() {
    assert!(to_filter(&[]).is_err());
    assert!(to_filter(&[cond(" ", Op::Is, text("x"))]).is_err());
    let blank = to_filter(&[cond("status", Op::Is, text("  "))]);
    assert!(blank.is_err_and(|e| e.contains("status")));
    assert!(to_filter(&[cond("author", Op::Is, Val::Me)]).is_ok());
}

#[test]
fn a_filter_the_builder_can_show_comes_back_as_the_same_rows() {
    let rows = vec![
        cond("status", Op::IsNot, text("published")),
        cond("author", Op::Is, Val::Me),
        cond("cover", Op::IsEmpty, text("")),
        cond("views", Op::After, text("100")),
    ];
    let filter = to_filter(&rows).unwrap_or_default();
    assert_eq!(parse(&filter), Some(rows));
    // Two fields in one object are an and, too.
    let both = json!({"status": {"_eq": "draft"}, "author": {"_eq": {"_fn": "auth.uid"}}});
    assert_eq!(parse(&both).map(|r| r.len()), Some(2));
}

#[test]
fn a_filter_the_builder_cannot_show_is_left_to_the_text_box() {
    for filter in [
        json!({"_or": [{"a": {"_eq": 1}}]}),
        json!({"a": {"_eq": 1, "_neq": 2}}),
        json!({"a": {"_not_in": [1]}}),
        json!({"a": {"_eq": [1, 2]}}),
        json!({"_and": [{"_or": []}]}),
        json!({"a": {"_is_empty": false}}),
        json!({}),
        json!([1]),
    ] {
        assert_eq!(parse(&filter), None, "{filter}");
    }
}

#[test]
fn a_field_of_a_related_item_is_a_dotted_path_and_back() {
    let filter = json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}});
    let rows = parse(&filter).unwrap_or_default();
    assert_eq!(rows, vec![cond("author.user_id", Op::Is, Val::Me)]);
    assert_eq!(to_filter(&rows), Ok(filter));
    assert_eq!(parse(&json!({"a": {"_or": [1]}})), None);
}

#[test]
fn a_rule_is_said_in_words() {
    let rows = [
        cond("status", Op::IsNot, text("published")),
        cond("author", Op::Is, Val::Me),
        cond("cover", Op::IsEmpty, text("")),
    ];
    assert_eq!(
        words(&rows),
        "status is not “published” and author is the signed-in person and cover is empty"
    );
}

#[test]
fn the_first_condition_without_a_value_is_the_one_still_to_finish() {
    let rows = [
        cond("title", Op::Is, text("x")),
        cond("status", Op::Is, text(" ")),
        cond("author", Op::Is, Val::Me),
    ];
    assert_eq!(missing(&rows).map(|c| c.field.as_str()), Some("status"));
    assert!(missing(&rows[..1]).is_none());
    assert!(missing(&[cond("status", Op::IsEmpty, text(""))]).is_none());
}

#[test]
fn a_new_rule_starts_with_status_when_there_is_one() {
    let fields = ["id".to_string(), "status".to_string()];
    assert_eq!(Cond::start(&fields).field, "status");
    assert_eq!(Cond::start(&["id".to_string()]).field, "id");
    assert_eq!(Cond::start(&[]).field, "");
}

#[test]
fn a_value_not_given_yet_says_pick_a_value_in_words() {
    // Changed with the design review of issue #106: the sentence used to show "…" for a value not given yet.
    assert_eq!(
        words(&[cond("status", Op::Is, text(" "))]),
        "status is Pick a value"
    );
}
