//! The fields of the system areas in the Access table and its side panel (issue #1141).
//!
//! The closest test is `the_public_role_offers_no_blocked_and_marks_an_old_deny` (`level_tests.rs`): it is given whether a cell can be
//! limited, and these say which cell can, and what the panel of an area reads.

use super::super::level::{draft_of, PRIVILEGES};
use super::super::panel_facts::Facts;
use super::*;
use crate::app::state::Schema;

fn limited(resource: &str) -> Vec<&'static str> {
    PRIVILEGES
        .into_iter()
        .filter(|p| can_limit(resource, p))
        .collect()
}

#[test]
fn some_is_offered_where_a_list_is_enforced() {
    assert_eq!(limited("articles"), PRIVILEGES);
    assert_eq!(limited("headla:users"), ["select", "insert", "update"]);
    assert_eq!(limited("headla:settings"), ["select", "update"]);
    assert_eq!(limited("headla:jobs"), Vec::<&str>::new());
}

#[test]
fn every_field_of_an_area_has_words_of_its_own() {
    for area in resources::all() {
        for privilege in PRIVILEGES {
            let fields = fields_of(area.id, privilege);
            assert_eq!(fields.len(), area.columns_for(privilege).len());
            let mut words: Vec<&String> = fields.iter().map(|(_, label)| label).collect();
            words.sort();
            words.dedup();
            assert_eq!(
                words.len(),
                fields.len(),
                "{}: two fields read the same",
                area.id
            );
            for (field, label) in &fields {
                let raw = label.starts_with("access-field-") || label.contains('_');
                assert!(!raw, "{} {field}: {label}", area.id);
            }
        }
    }
    let people = fields_of("headla:users", "update");
    let first = ("first_name".to_string(), "First name".to_string());
    assert!(people.contains(&first), "{people:?}");
    // What is read of a person and what is written are not the same fields (issue #1142).
    let seen = fields_of("headla:users", "select");
    let lock = ("locked_until".to_string(), "Locked until".to_string());
    assert!(seen.contains(&lock) && !people.contains(&lock), "{seen:?}");
    assert_eq!(fields_of("articles", "update"), []);
}

#[test]
fn the_panel_of_an_area_names_it_and_its_fields_in_words() {
    let mut d = draft_of(&[], &[], "desk", "headla:users", "update");
    d.fields = Some(vec!["first_name".into(), "status".into()]);
    let (facts, said) = Facts::of(&Schema::default(), &d, "Help desks");
    assert_eq!(facts.fields.len(), 6);
    assert_eq!(said.heading, "Help desks: edit users");
    assert_eq!(
        said.summary,
        "Help desks can edit all users, only the fields First name, Status."
    );
    assert!(!said.waiting);
}
