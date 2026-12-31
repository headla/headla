//! The value box and the rows of the rule builder: which field takes which kind of value, and the words under a row that compares
//! a field with the signed-in person where it cannot.

use super::*;

fn status() -> Vec<(String, Vec<Opt>)> {
    vec![(
        "status".to_string(),
        vec![
            Opt::new("published", "Published"),
            Opt::new("draft", "Draft"),
        ],
    )]
}

#[test]
fn a_field_with_choices_is_picked_for_is_and_is_not_and_typed_for_the_other_words() {
    let all = status();
    assert_eq!(choices_for(&all, "status", Op::Is).map(Vec::len), Some(2));
    assert_eq!(
        choices_for(&all, "status", Op::IsNot).map(Vec::len),
        Some(2)
    );
    assert!(choices_for(&all, "status", Op::Contains).is_none());
    assert!(choices_for(&all, "status", Op::Before).is_none());
    assert!(choices_for(&all, "title", Op::Is).is_none());
    assert!(choices_for(&[], "status", Op::Is).is_none());
}

// Closest test: `a_field_with_choices_is_picked_for_is_and_is_not_and_typed_for_the_other_words` (above), which has no unfit fields.
#[test]
fn the_signed_in_person_is_offered_only_where_the_field_can_hold_one() {
    let unfit = vec![(
        "views".to_string(),
        "Views cannot hold a person.".to_string(),
    )];
    assert_eq!(value_options("me", &unfit, &[], "title", Op::Is).len(), 1);
    assert!(value_options("me", &unfit, &[], "views", Op::Is).is_empty());
    let (kept, typed) = (
        Cond {
            field: "views".into(),
            op: Op::Is,
            value: Val::Me,
        },
        Cond {
            field: "views".into(),
            op: Op::Is,
            value: Val::Text("3".into()),
        },
    );
    assert_eq!(
        row_note(&unfit, &[], &kept),
        Some("Views cannot hold a person.")
    );
    assert_eq!(row_note(&unfit, &[], &typed), None);
    // "is empty" keeps the person chosen before, but compares nothing with it: no note.
    let emptied = Cond {
        op: Op::IsEmpty,
        ..kept.clone()
    };
    assert_eq!(row_note(&unfit, &[], &emptied), None);
    assert_eq!(row_note(&[], &[], &kept), None);
}

#[test]
fn the_remove_button_is_named_by_its_field_or_its_number() {
    let labels = vec![("status".to_string(), "Status".to_string())];
    assert_eq!(
        remove_label(&labels, "status", 0),
        "Remove the condition on Status"
    );
    assert_eq!(
        remove_label(&labels, "title", 0),
        "Remove the condition on title"
    );
    assert_eq!(remove_label(&labels, "", 2), "Remove condition 3");
}

#[test]
fn a_field_is_shown_by_its_label_and_a_path_or_unknown_field_by_its_key() {
    let fields = vec!["status".to_string(), "title".to_string()];
    let labels = vec![("status".to_string(), "Status".to_string())];
    let all = field_options(&fields, "author.user_id", &labels);
    let shown: Vec<(&str, &str)> = all
        .iter()
        .map(|o| (o.value.as_str(), o.label.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("status", "Status"),
            ("title", "title"),
            ("author.user_id", "author.user_id")
        ]
    );
}

// Closest test: `the_signed_in_person_is_offered_only_where_the_field_can_hold_one` (above); this one adds a JSON field, which takes the
// person with "contains" only (issue #1343, as on main).
#[test]
fn a_json_field_offers_and_allows_the_person_for_contains_only() {
    let unfit = vec![("tags".to_string(), "Tags cannot hold a person.".to_string())];
    let only = vec!["tags".to_string()];
    assert_eq!(
        value_options("me", &unfit, &only, "tags", Op::Contains).len(),
        1
    );
    assert!(value_options("me", &unfit, &only, "tags", Op::Is).is_empty());
    let row = |op| Cond {
        field: "tags".into(),
        op,
        value: Val::Me,
    };
    assert_eq!(row_note(&unfit, &only, &row(Op::Contains)), None);
    assert_eq!(
        row_note(&unfit, &only, &row(Op::Is)),
        Some("Tags cannot hold a person.")
    );
}
