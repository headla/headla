//! Roles, role memberships and the built-in roles. A role is identified by a UUID that never changes (a new
//! role gets a random version 4, issue #450; roles made before keep their version 7 ids); its
//! key is an optional, renamable word for people who script against it (issue #282).

use serde::{Deserialize, Serialize};

/// Id of the built-in role of requests that carry no token (fixed, see `docs/data-model.md`).
pub const ANON_ROLE: &str = "018f0000-0000-7000-8000-000000000001";
/// Id of the built-in role every signed-in user holds in addition to their own roles (fixed).
pub const AUTHENTICATED_ROLE: &str = "018f0000-0000-7000-8000-000000000002";
/// Key of the built-in role of visitors who are not signed in; it is read as well as the id.
pub const ANON_KEY: &str = "anon";
/// Key of the built-in role every signed-in user holds.
pub const AUTHENTICATED_KEY: &str = "authenticated";
/// PostgreSQL roles requests run as (`SET LOCAL ROLE`); neither is a superuser.
pub const DB_ANON_ROLE: &str = "headla_anon";
pub const DB_AUTHENTICATED_ROLE: &str = "headla_authenticated";
/// Key of the built-in Administrator role, the one role that is a superuser (issue #508).
pub const ADMINISTRATOR_KEY: &str = "administrator";
/// Longest key a role can have.
pub const KEY_MAX: usize = 64;

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Role {
    /// A UUID; immutable. New roles get a random version 4 (issue #450); older ones keep their version 7 ids.
    pub id: String,
    /// Optional, unique, renamable word that also finds the role (see [`check_key`]).
    #[serde(default)]
    pub key: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_superuser: bool,
    /// People with this role, or a role based on it (issue #1197), must sign in with a second factor.
    #[serde(default)]
    pub require_two_factor: bool,
    /// "May use the admin" (issue #1119): a person with this role may open a browser session of the admin. It limits no request of
    /// the API; who decides is `headla_access::panel_allowed`. A role stored without the word has the switch on.
    #[serde(default = "switched_on")]
    pub admin_access: bool,
    /// The id of the one role this role is based on (issue #1096). Read it through `Snapshot::base_chain`, never alone: the
    /// database can hold a loop. `headla_access::check_base` says which role it may be (issue #1198).
    #[serde(default)]
    pub based_on: Option<String>,
    /// The networks people and tokens with this role, or a role based on it (issue #1197), may come from (`203.0.113.0/24` or one
    /// address, issue #1173); empty: any address. Read by `headla_access::address_allowed`, checked by `headla_access::check_list`
    /// before it is saved.
    #[serde(default)]
    pub ip_allow: Vec<String>,
}

/// A change to a role; None leaves a value as it is stored. An empty `key` removes the key.
#[derive(Default, Debug, Clone)]
pub struct RolePatch {
    pub name: Option<String>,
    pub key: Option<String>,
    pub description: Option<String>,
    pub require_two_factor: Option<bool>,
    /// "May use the admin" (issue #1119); it stays on for the Administrator role.
    pub admin_access: Option<bool>,
    /// The role it is based on (issue #1198); `Some(None)` clears it. A request gives an id or key, the repository gets the id.
    pub based_on: Option<Option<String>>,
    /// The new address list (issue #1272); an empty one clears it.
    pub ip_allow: Option<Vec<String>>,
}

fn switched_on() -> bool {
    true
}

impl Role {
    /// `anon` and `authenticated` are given automatically.
    pub fn built_in(&self) -> bool {
        self.id == ANON_ROLE || self.id == AUTHENTICATED_ROLE
    }

    /// The built-in Administrator role with the id `id`: the only superuser role. It is made by the first-run setup
    /// (and the demo content); no other code path sets the superuser flag (`crates/arch/tests/superuser.rs`).
    pub fn administrator(id: &str) -> Role {
        Role {
            id: id.into(),
            key: Some(ADMINISTRATOR_KEY.into()),
            name: "Administrator".into(),
            description: "Full access to everything".into(),
            is_superuser: true,
            require_two_factor: false,
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        }
    }

    /// Is this the built-in Administrator role? Its key says so (it keeps its key and stays), never the flag alone: a
    /// role made a superuser by an earlier build is not it, and loses the flag when Headla starts.
    pub fn is_administrator(&self) -> bool {
        self.key.as_deref() == Some(ADMINISTRATOR_KEY)
    }

    /// Does `reference` name this role, by its id or by its key?
    pub fn is_named(&self, reference: &str) -> bool {
        self.id == reference || self.key.as_deref() == Some(reference)
    }
}

const LAST_ADMINISTRATOR: &str =
    "This is the last active administrator. Add someone else to the Administrator role first.";

/// The refusal of a change that would leave no active administrator (issue #508): a rule of the project, so `409`.
pub fn last_administrator() -> crate::ApiError {
    crate::ApiError::conflict(LAST_ADMINISTRATOR)
}

/// The same refusal, pointed at the field of the change that caused it (`status` or `roles`), so a client can tell it
/// from any other conflict and mark the field.
pub fn last_administrator_at(field: &str) -> crate::ApiError {
    crate::ApiError::conflict_at(field, LAST_ADMINISTRATOR)
}

/// The refusal of a change of a person's roles that was checked against roles they no longer have (issue #1106). It names no
/// field: a conflict that names `roles` is the last administrator (see [`last_administrator_at`]).
pub fn roles_changed_meanwhile() -> crate::ApiError {
    crate::ApiError::conflict(
        "Someone else changed the roles of this person at the same time. Load the person again and repeat your change.",
    )
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct UserRole {
    pub user_id: String,
    pub role_id: String,
}

/// An access policy attached to a role (issue #1327): the members of the role hold the policy's grants. What a role holds is read
/// through `Snapshot::held`, never from these alone.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct RolePolicy {
    pub role_id: String,
    pub policy_id: String,
}

/// Is `text` a UUID in the canonical lower-case form (8-4-4-4-12 hexadecimal digits)?
pub fn is_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    groups.len() == 5
        && groups.iter().zip(lengths).all(|(g, n)| {
            g.len() == n
                && g.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
}

/// Check a role key: 1 to [`KEY_MAX`] characters, lower-case ASCII letters, digits, `-` and `_`, starting with a
/// letter; a UUID is not a key, because it is an id. Returns the key the role keeps (the text as given, trimmed).
pub fn check_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    let first_ok = key.chars().next().is_some_and(|c| c.is_ascii_lowercase());
    let rest_ok = key
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if key.is_empty() || key.len() > KEY_MAX || !first_ok || !rest_ok {
        return Err(format!(
            "A key is 1 to {KEY_MAX} characters: lower-case letters, digits, - and _, starting with a letter."
        ));
    }
    if is_uuid(key) {
        return Err("A key can't look like an id.".into());
    }
    Ok(key.to_string())
}

#[cfg(test)]
#[path = "role_tests.rs"]
mod tests;
