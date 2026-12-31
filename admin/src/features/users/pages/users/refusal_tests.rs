//! What the page of a person says when the server keeps the last active administrator (issue #508): the server names the field
//! of the refused change, and only that refusal gets the page's own words.

use super::*;
use crate::api::{FieldProblem, Refused};

fn person(status: &str, roles: &[&str]) -> User {
    User {
        id: "u1".into(),
        email: Some("admin@example.com".into()),
        first_name: Some("Admin".into()),
        last_name: Some("User".into()),
        roles: Some(roles.iter().map(|r| r.to_string()).collect()),
        status: Some(status.into()),
        last_access: Some(None),
        time_zone: None,
        locked_until: None,
    }
}

fn draft(status: &str, roles: &[&str]) -> UserDraft {
    UserDraft {
        id: Some("u1".into()),
        status: status.into(),
        roles: roles.iter().map(|r| r.to_string()).collect(),
        ..UserDraft::default()
    }
}

const LAST: &str =
    "This is the last active administrator. Add someone else to the Administrator role first.";

/// The refusal of the last administrator, as the server sends it: a conflict that names the field of the change.
fn kept(field: &str) -> Refused {
    Refused {
        code: "STATE_CONFLICT".into(),
        message: LAST.into(),
        fields: vec![FieldProblem {
            field: field.into(),
            reason: "INVALID_VALUE".into(),
            message: LAST.into(),
        }],
        ..Refused::default()
    }
}

#[test]
fn a_suspension_of_the_last_administrator_names_the_action_and_the_status_field() {
    let before = person("active", &["administrator"]);
    let said = said_of(
        &kept("status"),
        Some(&before),
        &draft("suspended", &["administrator"]),
    );
    assert_eq!(said.title, "Can't suspend the last administrator");
    assert_eq!(said.field, Some(Field::Status));
    assert!(said.text.contains("Admin User"), "{}", said.text);
    assert!(said.text.contains("Status"), "{}", said.text);
    let archived = said_of(
        &kept("status"),
        Some(&before),
        &draft("archived", &["administrator"]),
    );
    assert_eq!(archived.title, "Can't archive the last administrator");
}

#[test]
fn taking_the_last_administrator_out_of_the_role_names_the_roles_field() {
    let before = person("active", &["administrator", "editor"]);
    let said = said_of(&kept("roles"), Some(&before), &draft("active", &["editor"]));
    assert_eq!(
        said.title,
        "Can't take the last administrator out of the Administrator role"
    );
    assert_eq!(said.field, Some(Field::Roles));
    assert!(said.text.contains("Roles"), "{}", said.text);
}

#[test]
fn any_other_refusal_keeps_the_general_title_and_the_message_of_the_server() {
    // A conflict that names no field (the two-factor rule of a role added in the same save) is not the last administrator,
    // even when the same save also suspends an administrator.
    let before = person("active", &["administrator"]);
    let other = Refused {
        code: "STATE_CONFLICT".into(),
        message: "Set up two-factor sign-in first.".into(),
        ..Refused::default()
    };
    let said = said_of(
        &other,
        Some(&before),
        &draft("suspended", &["administrator", "editor"]),
    );
    assert_eq!(
        (said.title.as_str(), said.text.as_str(), said.field),
        (
            "Something went wrong",
            "Set up two-factor sign-in first.",
            None
        )
    );
    let taken = Refused {
        code: "DUPLICATE_VALUE".into(),
        message: "That email is taken.".into(),
        fields: vec![FieldProblem {
            field: "email".into(),
            reason: "DUPLICATE_VALUE".into(),
            message: "taken".into(),
        }],
        ..Refused::default()
    };
    let said = said_of(
        &taken,
        Some(&before),
        &draft("suspended", &["administrator"]),
    );
    assert_eq!(
        (said.title.as_str(), said.text.as_str(), said.field),
        ("Something went wrong", "That email is taken.", None)
    );
}

// New: closest is the test above that reads `said_of`; this one reads the spoken hint, which only a named field has.
#[test]
fn only_a_refusal_that_names_a_field_has_a_spoken_hint() {
    let said = said_of(
        &kept("status"),
        Some(&person("active", &["admin"])),
        &draft("suspended", &["admin"]),
    );
    assert_eq!(hint_of(&Some(said)), t!("users-last-admin-status-field"));
    assert_eq!(hint_of(&None), "");
    assert_eq!(hint_of(&Some(Said::general("Offline".into()))), "");
}
