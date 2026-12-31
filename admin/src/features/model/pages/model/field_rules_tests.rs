//! The actions the Rules tab offers for a field (issue #1296), and which fields can have a formula.

use super::{action_choices, takes_value, FieldDraft};

/// A field `name` of this kind that points at `related` (empty: at nothing).
fn draft(name: &str, kind: &str, related: &str) -> FieldDraft {
    FieldDraft {
        name: name.into(),
        kind: kind.into(),
        related: related.into(),
        ..FieldDraft::default()
    }
}

fn offered(kind: &str, now: &str) -> Vec<&'static str> {
    ids(&draft("lines", kind, ""), now)
}

fn ids(d: &FieldDraft, now: &str) -> Vec<&'static str> {
    action_choices(d, now).iter().map(|a| a.id()).collect()
}

// The closest test is `a_required_rule_is_refused_on_a_field_without_a_column_and_the_rules_that_need_none_are_not` in the core: it says
// what the server refuses, and no test of the admin reads the Rules tab.
#[test]
fn a_field_that_shows_linked_items_offers_no_action_that_needs_a_column() {
    let all = ["show", "required", "readonly", "set", "valid"];
    for kind in ["string", "uuid"] {
        assert_eq!(offered(kind, "show"), all, "{kind}");
    }
    for kind in ["o2m", "m2m", "o2o-inverse"] {
        assert_eq!(
            offered(kind, "show"),
            ["show", "readonly", "valid"],
            "{kind}"
        );
    }
    // A rule stored before the server refused it still shows its own action, so a person can see what to remove.
    assert_eq!(
        offered("o2m", "required"),
        ["show", "required", "readonly", "valid"]
    );
}

// Closest test: the one above; it is about the fields without a column, which take no `required` rule either.
#[test]
fn a_link_and_the_key_are_offered_no_formula_and_no_rule_that_gives_a_value() {
    let kept = ["show", "required", "readonly", "valid"];
    let links = [
        draft("author", "m2o", "people"),
        draft("cover", "o2o", "people"),
        draft("owner", "uuid", "users"),
        draft("id", "integer", ""),
    ];
    for d in &links {
        assert_eq!(ids(d, "show"), kept, "{}", d.name);
        assert!(!takes_value(d), "{}", d.name);
        // A rule stored before the server refused it still says what it is.
        assert!(ids(d, "set").contains(&"set"), "{}", d.name);
    }
    for d in [draft("code", "uuid", ""), draft("title", "string", "")] {
        assert!(takes_value(&d), "{}", d.name);
    }
}
