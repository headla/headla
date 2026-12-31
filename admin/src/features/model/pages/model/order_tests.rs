//! Moving a field in the list: one place up or down, never past the ends, never the primary key.

use super::moved;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_field_moves_one_place_up_or_down() {
    let order = names(&["id", "title", "body", "views"]);
    assert_eq!(
        moved(&order, "body", false),
        Some(names(&["id", "body", "title", "views"]))
    );
    assert_eq!(
        moved(&order, "body", true),
        Some(names(&["id", "title", "views", "body"]))
    );
}

#[test]
fn nothing_moves_past_the_ends_and_the_primary_key_stays_first() {
    let order = names(&["id", "title", "body"]);
    assert_eq!(moved(&order, "body", true), None, "already last");
    assert_eq!(
        moved(&order, "title", false),
        None,
        "the key keeps the first place"
    );
    assert_eq!(moved(&order, "id", true), None);
    assert_eq!(moved(&order, "ghost", true), None);
    assert_eq!(moved(&names(&[]), "id", true), None);
}
