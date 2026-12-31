//! Tests of the Details tab's draft (issue #419): what a save sends, and where a refused key is said.
//!
//! The closest tests are `the_menu_of_a_role_offers_only_what_the_person_may_do` (`head.rs`) and the refusal tests of the page of a
//! person (`users/pages/users/refusal_tests.rs`); neither can be extended: the first knows only the menu of the header, the second
//! the refusals of a person's page, and none of them knows the name, description and key a role's Details tab saves.

use super::*;
use crate::api::{FieldProblem, Refused};

fn reviewer() -> Role {
    Role {
        id: "0190a7c2-0000-7000-8000-000000000001".into(),
        key: Some("reviewer".into()),
        name: "Reviewer".into(),
        description: "Reads articles".into(),
        admin_access: true,
        ..Role::default()
    }
}

#[test]
fn the_tab_shows_the_roles_own_values_until_a_field_of_this_role_changes() {
    let role = reviewer();
    let shown = Details::of(&role, &None);
    assert_eq!(
        (shown.name.as_str(), shown.key.as_str()),
        ("Reviewer", "reviewer")
    );
    let other = Details {
        id: "another".into(),
        key: "other".into(),
        ..shown.clone()
    };
    assert_eq!(
        Details::of(&role, &Some(other)).key,
        "reviewer",
        "a draft of another role is not shown"
    );
    let typed = Details {
        key: "content-reviewer".into(),
        ..shown
    };
    assert_eq!(Details::of(&role, &Some(typed)).key, "content-reviewer");
    let keyless = Role {
        key: None,
        ..reviewer()
    };
    assert_eq!(
        Details::of(&keyless, &None).key,
        "",
        "a role with no key shows an empty box"
    );
}

#[test]
fn a_save_sends_the_key_only_when_it_changed_and_an_empty_box_clears_it() {
    let role = reviewer();
    let same = Details::of(&role, &None).change(&role);
    assert_eq!(
        same.key, None,
        "an unchanged key is not sent (the Administrator role refuses any other)"
    );
    assert_eq!(same.name.as_deref(), Some("Reviewer"));
    let renamed = Details {
        name: "  Content reviewer ".into(),
        key: " content-reviewer ".into(),
        ..Details::of(&role, &None)
    };
    let change = renamed.change(&role);
    assert_eq!(change.key.as_deref(), Some("content-reviewer"));
    assert_eq!(change.name.as_deref(), Some("Content reviewer"));
    let cleared = Details {
        key: "   ".into(),
        ..Details::of(&role, &None)
    };
    assert_eq!(
        cleared.change(&role).key.as_deref(),
        Some(""),
        "an empty box removes the key"
    );
    let keyless = Role {
        key: None,
        ..reviewer()
    };
    assert_eq!(
        Details::of(&keyless, &None).change(&keyless).key,
        None,
        "no key before and none after sends nothing"
    );
}

#[test]
fn a_refusal_that_names_the_key_is_said_at_the_key_box() {
    let taken = "The key \"editor\" is already used by another role.";
    let refused = Refused {
        code: "DUPLICATE_VALUE".into(),
        message: taken.into(),
        fields: vec![FieldProblem {
            field: "key".into(),
            reason: "DUPLICATE_VALUE".into(),
            message: taken.into(),
        }],
        ..Refused::default()
    };
    assert_eq!(key_problem(&refused).as_deref(), Some(taken));
    let other = Refused::plain("The network is down.");
    assert_eq!(
        key_problem(&other),
        None,
        "a refusal of no field stays a general message"
    );
}

#[test]
fn only_a_role_people_made_has_a_key_that_can_change() {
    assert!(key_editable(&reviewer()));
    let built_in = Role {
        built_in: true,
        ..reviewer()
    };
    let administrator = Role {
        is_superuser: true,
        ..reviewer()
    };
    assert!(!key_editable(&built_in) && !key_editable(&administrator));
}

/// When a save comes back, only the key's message changes, and only while the draft still holds what was sent (review round 1). It
/// belongs to `a_refusal_that_names_the_key_is_said_at_the_key_box`, which sets up the same refusal; it stands apart only because one
/// test may not pass 60 lines.
#[test]
fn a_save_that_comes_back_keeps_what_was_typed_meanwhile() {
    let taken = "The key \"editor\" is already used by another role.";
    let sent = Details {
        key: "editor".into(),
        ..Details::of(&reviewer(), &None)
    };
    let said = settled(Some(sent.clone()), &sent, taken.to_string());
    assert_eq!(said.as_ref().map(|d| d.key_error.as_str()), Some(taken));
    let typed_on = Details {
        name: "Typed while saving".into(),
        ..sent.clone()
    };
    assert_eq!(
        settled(Some(typed_on.clone()), &sent, taken.to_string()),
        Some(Details {
            key_error: taken.into(),
            ..typed_on
        }),
        "a name typed while the save ran is kept"
    );
    let new_key = Details {
        key: "editor-2".into(),
        ..sent.clone()
    };
    assert_eq!(
        settled(Some(new_key.clone()), &sent, taken.to_string()),
        Some(new_key),
        "a key typed while the save ran gets no message about the old one"
    );
    let refused_before = Details {
        key_error: taken.into(),
        ..sent.clone()
    };
    assert_eq!(
        settled(Some(refused_before), &sent, String::new()).map(|d| d.key_error),
        Some(String::new()),
        "a save that went through clears an earlier message"
    );
    let other_role = Details {
        id: "another".into(),
        ..sent.clone()
    };
    assert_eq!(
        settled(Some(other_role.clone()), &sent, taken.to_string()),
        Some(other_role)
    );
    assert_eq!(
        settled(None, &sent, taken.to_string()),
        None,
        "a draft cancelled while the save ran stays cancelled"
    );
}

/// "May use the admin" (issue #1252). It belongs to `a_save_sends_the_key_only_when_it_changed_and_an_empty_box_clears_it`, which sets
/// up the same role and the same save; it stands apart only because that test is near the 60 lines one test may have.
#[test]
fn the_switch_round_trips() {
    let role = reviewer();
    assert!(
        role.admin_access,
        "the switch is on for a role the demo made"
    );
    let shown = Details::of(&role, &None);
    assert!(shown.admin_access, "the tab shows the role's own value");
    assert_eq!(
        shown.change(&role).admin_access,
        None,
        "an unchanged switch is not sent"
    );
    let off = Details {
        admin_access: false,
        ..shown
    };
    assert_eq!(
        off.change(&role).admin_access,
        Some(false),
        "a switch turned off is sent"
    );
    let saved = Role {
        admin_access: false,
        ..reviewer()
    };
    assert!(
        !Details::of(&saved, &None).admin_access,
        "the page reads the saved value back"
    );
    let on = Details::of(&saved, &None);
    assert_eq!(
        Details {
            admin_access: true,
            ..on
        }
        .change(&saved)
        .admin_access,
        Some(true),
        "turned on again, it is sent"
    );
}

/// Extends the key tests above (`change` sends a field only when it differs): the base is sent when it changed, `null` clears it, and
/// a built-in role never sends one (issue #1367).
#[test]
fn a_changed_base_is_sent_and_an_empty_choice_clears_it() {
    let role = reviewer();
    let mut d = Details::of(&role, &None);
    assert_eq!(d.change(&role).based_on, None, "unchanged: not sent");
    d.based_on = "author".into();
    assert_eq!(d.change(&role).based_on, Some(Some("author".into())));
    let based = Role {
        based_on: Some("author".into()),
        ..reviewer()
    };
    let mut cleared = Details::of(&based, &None);
    cleared.based_on = String::new();
    assert_eq!(cleared.change(&based).based_on, Some(None));
    let built_in = Role {
        built_in: true,
        ..reviewer()
    };
    let mut fixed = Details::of(&built_in, &None);
    fixed.based_on = "author".into();
    assert_eq!(fixed.change(&built_in).based_on, None);
}
