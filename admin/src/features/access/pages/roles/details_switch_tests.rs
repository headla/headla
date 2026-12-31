//! Tests of "May use the admin" on the Details tab (issues #1252, #1334): for which roles it is shown, who can set it and what the note
//! above it says. The closest tests are those of the draft in `details_tests.rs`, which is at its size limit.

use super::*;

fn reviewer() -> Role {
    Role {
        id: "0190a7c2-0000-7000-8000-000000000001".into(),
        key: Some("reviewer".into()),
        name: "Reviewer".into(),
        admin_access: true,
        ..Role::default()
    }
}

#[test]
fn the_switch_is_not_shown_for_the_administrator_and_the_anonymous_role() {
    let administrator = Role {
        is_superuser: true,
        built_in: true,
        ..reviewer()
    };
    assert!(!panel_switch_shown(&administrator));
    assert!(panel_switch_shown(&reviewer()));
    let anonymous = Role {
        id: headla_core::access::ANON_ROLE.into(),
        built_in: true,
        ..reviewer()
    };
    assert!(
        !panel_switch_shown(&anonymous),
        "a visitor who is not signed in never uses the admin (issue #1334)"
    );
}

/// The closest test is `the_switch_is_not_shown_for_the_administrator_and_the_anonymous_role`; it asks only whether the switch is shown,
/// and this asks who can set it and what Save sends for the built-in signed-in role, whose value decides for every person with no role of their own.
#[test]
fn the_built_in_signed_in_role_has_a_switch_and_a_save_for_a_person_who_changes_roles() {
    let signed_in = Role {
        id: headla_core::access::AUTHENTICATED_ROLE.into(),
        built_in: true,
        ..reviewer()
    };
    let anonymous = Role {
        id: headla_core::access::ANON_ROLE.into(),
        built_in: true,
        ..reviewer()
    };
    assert!(
        !panel_switch_editable(&anonymous, false),
        "nobody signs in with the anonymous role"
    );
    assert!(panel_switch_editable(&signed_in, false));
    assert!(
        !panel_switch_editable(&signed_in, true),
        "a reader only reads it"
    );
    assert!(
        !panel_switch_editable(
            &Role {
                is_superuser: true,
                built_in: true,
                ..reviewer()
            },
            false
        ),
        "never for the Administrator role"
    );
    assert!(panel_switch_editable(&reviewer(), false));
    let off = Details {
        admin_access: false,
        ..Details::of(&signed_in, &None)
    };
    let sent = off.change(&signed_in);
    assert_eq!(sent.admin_access, Some(false));
    assert_eq!(
        (sent.name, sent.description, sent.key),
        (None, None, None),
        "a built-in role keeps its name, description and key"
    );
}

/// The closest test is `the_built_in_signed_in_role_has_a_switch_and_a_save_for_a_person_who_changes_roles`; it cannot be extended,
/// because it knows who can set the switch and no words, and this reads the note the tab shows above it.
#[test]
fn the_note_of_a_built_in_role_does_not_say_that_a_switch_beside_it_cannot_be_changed() {
    let role = |id: &str| Role {
        id: id.into(),
        built_in: true,
        ..reviewer()
    };
    let signed_in = role(headla_core::access::AUTHENTICATED_ROLE);
    assert_eq!(
        built_in_note(&signed_in, false),
        "This built-in role is given automatically. Its name, description and key cannot be changed."
    );
    let fixed = "Built-in roles are given automatically and cannot be changed.";
    let anonymous = role(headla_core::access::ANON_ROLE);
    assert_eq!(built_in_note(&anonymous, false), fixed);
    assert_eq!(
        built_in_note(&signed_in, true),
        fixed,
        "a reader sets nothing"
    );
}
