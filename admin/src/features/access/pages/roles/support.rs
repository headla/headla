//! A helper of the tests of a role's page (issue #533): one grant of the role `editor`, shared by the levels and the plain
//! sentences, so each test file keeps only its own cases; and a chain of roles based on each other (issue #1471).

use headla_wire::access::{Grant, Role};

/// A grant of `editor` on `coll`, its privilege, effect and (when some) columns.
pub(super) fn grant(
    coll: &str,
    privilege: &str,
    effect: &str,
    columns: Option<Vec<&str>>,
) -> Grant {
    Grant {
        id: 1,
        role: "editor".into(),
        collection: coll.into(),
        privilege: privilege.into(),
        effect: effect.into(),
        columns: columns.map(|c| c.into_iter().map(String::from).collect()),
        presets: None,
    }
}

/// A role with this key and base; its name is its id in capitals.
pub(super) fn role(id: &str, key: Option<&str>, based_on: Option<&str>) -> Role {
    Role {
        id: id.into(),
        key: key.map(String::from),
        name: id.to_uppercase(),
        based_on: based_on.map(String::from),
        ..Role::default()
    }
}

/// Three roles in a chain: `staff` is based on `lead`, and `lead` on `author`.
pub(super) fn chain() -> Vec<Role> {
    vec![
        role("staff", None, Some("lead")),
        role("lead", None, Some("author")),
        role("author", None, None),
    ]
}
