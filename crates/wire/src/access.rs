//! The shapes of the access domain: roles, access policies, the grants a role has, and its row policies, and the bodies that make and change them.

use crate::nullable::nullable;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One role, as `GET /roles` shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Role {
    /// The UUID of the role; it never changes.
    pub id: String,
    /// The optional key a script may find the role by; none when the role has no key.
    pub key: Option<String>,
    pub name: String,
    pub description: String,
    /// The built-in Administrator role, the only superuser role: it may do everything.
    pub is_superuser: bool,
    /// The roles every visitor and every signed-in person has (they cannot be changed or given).
    pub built_in: bool,
    /// The ids of the people who hold the role.
    pub users: Vec<String>,
    /// A person with this role must sign in with a second factor.
    pub require_two_factor: bool,
    /// "May use the admin": a person may open a browser session of the admin when one of their own roles has this on. It does not
    /// limit the API.
    pub admin_access: bool,
    /// The networks people and tokens with this role may come from (`203.0.113.0/24`; one address is `203.0.113.7/32`); empty: any
    /// address.
    pub ip_allow: Vec<String>,
    /// The id of the role this role is based on: its members also have the permissions of that role. Left out when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    /// The ids of the access policies attached to the role: its members also have their permissions.
    pub access_policies: Vec<String>,
}

/// One access policy: a named, reusable set of permissions. It has no members and is never an administrator.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccessPolicy {
    /// The UUID of the policy; it never changes.
    pub id: String,
    pub name: String,
    pub description: String,
    /// The ids of the roles the policy is attached to.
    pub roles: Vec<String>,
}

/// One grant: a role or an access policy may (or may not) use a privilege on a collection or a system resource, on all columns or on a list of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Grant {
    pub id: i64,
    /// The id of the role or of the access policy that holds the grant.
    pub role: String,
    pub collection: String,
    /// `select`, `insert`, `update` or `delete`.
    pub privilege: String,
    /// `allow` or `deny`.
    pub effect: String,
    /// The columns the grant covers; none: all of them.
    pub columns: Option<Vec<String>>,
    /// The fields the server fills in when a write leaves them out, each with its value: a fixed one, `{"_fn": "auth.uid"}` or
    /// `{"_fn": "now"}`. Left out when there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub presets: Option<Map<String, Value>>,
}

/// One row policy: which rows of a collection a role or an access policy sees or may write. `using` and `check` are filter documents (the filter
/// language of `/items`, which has no fixed keys), or none.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Policy {
    pub id: i64,
    /// The id of the role or of the access policy the rule belongs to.
    pub role: String,
    pub collection: String,
    pub privilege: String,
    pub name: String,
    /// Which existing rows are visible or affected.
    pub using: Option<Value>,
    /// What new or changed rows must satisfy.
    pub check: Option<Value>,
}

/// The name of the role with this id, None when there is no such role in `roles` (the caller may not read it).
pub fn role_name<'a>(roles: &'a [Role], id: &str) -> Option<&'a str> {
    let found = roles.iter().find(|r| r.id == id);
    found.map(|r| r.name.as_str())
}

/// `POST /roles`: a new role. It gets its rights through grants: superuser is not a setting (issue #508).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewRole {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// "May use the admin"; left out, it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_access: Option<bool>,
    /// The id or key of the role it is based on; left out, there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    /// The networks or single addresses its people and tokens may come from; left out, any address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_allow: Option<Vec<String>>,
}

/// `PATCH /roles/{id}`: what changes; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoleChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The new key of the role; an empty word removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The new address list, which takes the place of the old one; an empty list clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_allow: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_two_factor: Option<bool>,
    /// "May use the admin"; it cannot be turned off for the Administrator role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_access: Option<bool>,
    /// The id or key of the role it is based on; `null` clears it; not given: unchanged.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub based_on: Option<Option<String>>,
}

/// `POST /access-policies`: a new access policy, with no permissions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewAccessPolicy {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// `PATCH /access-policies/{id}`: what changes; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccessPolicyChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// `POST /permissions`: a grant to make or to replace (one for each role, collection and privilege).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GrantBody {
    pub role: String,
    pub collection: String,
    pub privilege: String,
    pub effect: String,
    /// The columns; none: all of them.
    pub columns: Option<Vec<String>>,
    /// The presets of a grant to add or change items. Left out: the grant that is replaced keeps its own; `null` or `{}`: none.
    #[serde(
        default,
        deserialize_with = "crate::nullable::nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub presets: Option<Option<Map<String, Value>>>,
}

/// `POST /policies` and `PATCH /policies/{id}`: a row policy.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PolicyBody {
    pub role: String,
    pub collection: String,
    pub privilege: String,
    pub name: String,
    pub using: Value,
    pub check: Value,
}

crate::json_read!(Role {
    id,
    key,
    name,
    description: default,
    is_superuser: default,
    built_in: default,
    users: default,
    require_two_factor: default,
    admin_access,
    ip_allow,
    based_on: default,
    access_policies: default
});

crate::json_read!(AccessPolicy {
    id,
    name,
    description: default,
    roles: default
});

crate::json_read!(Grant {
    id,
    role,
    collection,
    privilege,
    effect,
    columns: default,
    presets: default
});

crate::json_read!(Policy {
    id,
    role,
    collection,
    privilege,
    name,
    using: default,
    check: default
});

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
