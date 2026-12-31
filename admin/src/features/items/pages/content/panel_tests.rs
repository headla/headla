//! Tests of how the filter panel puts a condition among the others: a new one, one that is an alternative to the one before, and one that is
//! edited in its place.

use super::*;

fn f(field: &str, or: u8) -> Filter {
    Filter::of(field, "_eq", &["x".to_string()], or)
}

#[test]
fn a_new_condition_is_anded_and_an_alternative_joins_the_group_of_the_one_before() {
    let mut state = vec![];
    added(&mut state, None, f("a", 0), true);
    assert_eq!(
        state.iter().map(|x| x.or).collect::<Vec<_>>(),
        [0],
        "nothing before it: it stands alone"
    );
    added(&mut state, None, f("b", 0), false);
    added(&mut state, None, f("c", 0), true);
    // `c` is an alternative to `b`: both are one group now, and `a` is still alone.
    assert_eq!(state.iter().map(|x| x.or).collect::<Vec<_>>(), [0, 1, 1]);
    added(&mut state, None, f("d", 0), true);
    assert_eq!(
        state.iter().map(|x| x.or).collect::<Vec<_>>(),
        [0, 1, 1, 1],
        "a third alternative joins the same group"
    );
    added(&mut state, None, f("e", 0), false);
    added(&mut state, None, f("g", 0), true);
    assert_eq!(
        state.iter().map(|x| x.or).collect::<Vec<_>>(),
        [0, 1, 1, 1, 2, 2],
        "a later pair is a group of its own"
    );
}

#[test]
fn an_edited_condition_stays_in_its_place_and_its_group() {
    let mut state = vec![f("a", 0), f("b", 1), f("c", 1)];
    added(&mut state, Some(2), f("z", 0), true);
    assert_eq!(
        state
            .iter()
            .map(|x| (x.field.as_str(), x.or))
            .collect::<Vec<_>>(),
        [("a", 0), ("b", 1), ("z", 1)]
    );
    // An index that is no longer there adds the condition instead.
    added(&mut state, Some(9), f("y", 0), false);
    assert_eq!(state.len(), 4);
}

// The closest test is `a_chip_reads_in_the_words_of_the_field_and_the_condition` (chips); it cannot be extended because it reads chips, and
// this reads the choices the panel offers for a value.
#[test]
fn the_value_of_a_choice_a_yes_or_no_and_a_link_is_picked_from_a_list_and_the_others_are_typed() {
    let field = |kind: &str, choices: &[&str]| FieldInfo {
        field: "f".into(),
        kind: kind.into(),
        choices: choices.iter().map(|c| c.to_string()).collect(),
        ..FieldInfo::default()
    };
    let none = Relations::new();
    let status = field("string", &["draft", "archived"]);
    assert_eq!(
        value_options(&status, Class::Choice, &none),
        [
            ("draft".to_string(), "Draft".to_string()),
            ("archived".to_string(), "Archived".to_string())
        ]
    );
    assert_eq!(
        value_options(&field("boolean", &[]), Class::Bool, &none).len(),
        2
    );
    let related = Relations::from([("f".to_string(), vec![("1".to_string(), "Mara".to_string())])]);
    assert_eq!(
        value_options(&field("m2o", &[]), Class::Relation(None), &related),
        [("1".to_string(), "Mara".to_string())]
    );
    assert!(value_options(&field("integer", &[]), Class::Number, &none).is_empty());
}
