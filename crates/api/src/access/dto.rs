//! Role, access policy, grant and row-policy DTOs.

use headla_core::*;
use headla_services::{AccessPolicyWithRoles, GrantRequest, NewRole, RolePatch, RoleWithMembers};
use headla_wire::access as wire;
use serde::Deserialize;
use serde_json::{Map, Value};

/// A role as the API shows it: the wire shape of `headla-wire`.
pub fn role_wire(r: &RoleWithMembers) -> wire::Role {
    let role = &r.role;
    wire::Role {
        id: role.id.clone(),
        key: role.key.clone(),
        name: role.name.clone(),
        description: role.description.clone(),
        is_superuser: role.is_superuser,
        built_in: role.built_in(),
        users: r.members.clone(),
        require_two_factor: role.require_two_factor,
        admin_access: role.admin_access,
        based_on: role.based_on.clone(),
        ip_allow: role.ip_allow.clone(),
        access_policies: r.policies.clone(),
    }
}

/// A role as the API answers it, with the name and description of a built-in role in the reader's language `lang` while
/// nobody has changed them (issue #239; the export keeps the saved words).
pub fn role_json(r: &RoleWithMembers, lang: &str) -> Value {
    let mut wire = role_wire(r);
    (wire.name, wire.description) = headla_core::i18n::builtin::role_words(lang, &r.role);
    serde_json::to_value(wire).unwrap_or(Value::Null)
}

/// An access policy as the API shows it (`/access-policies` and `GET /model/export`): the wire shape of `headla-wire`.
pub fn access_policy_wire(p: &AccessPolicyWithRoles) -> wire::AccessPolicy {
    wire::AccessPolicy {
        id: p.policy.id.clone(),
        name: p.policy.name.clone(),
        description: p.policy.description.clone(),
        roles: p.roles.clone(),
    }
}

/// A grant as the API shows it: the wire shape of `headla-wire`.
pub fn grant_wire(g: &Grant) -> wire::Grant {
    wire::Grant {
        id: g.id,
        role: g.role_id.clone(),
        collection: g.collection.clone(),
        privilege: g.privilege.clone(),
        effect: g.effect.clone(),
        columns: g.columns.clone(),
        presets: g.presets.clone(),
    }
}

pub fn grant_json(g: &Grant) -> Value {
    serde_json::to_value(grant_wire(g)).unwrap_or(Value::Null)
}

pub fn row_policy_json(p: &RowPolicy) -> Value {
    let wire = wire::Policy {
        id: p.id,
        role: p.role_id.clone(),
        collection: p.collection.clone(),
        privilege: p.privilege.clone(),
        name: p.name.clone(),
        using: p.using_expr.clone(),
        check: p.check_expr.clone(),
    };
    serde_json::to_value(wire).unwrap_or(Value::Null)
}

// Every field is kept as it was sent, and `new_role` reads it with the reader `role_patch` uses, so a value of the wrong type is an
// error on its field and not a body that cannot be read (issue #1461).
/// `POST /roles`
#[derive(Deserialize, Default)]
#[serde(default)]
#[derive(Debug, utoipa::ToSchema)]
pub struct NewRoleBody {
    #[schema(value_type = String, default = "")]
    pub name: Option<Value>,
    #[schema(value_type = String, default = "")]
    pub description: Option<Value>,
    /// "May use the admin": left out, it is on.
    #[schema(value_type = Option<bool>)]
    pub admin_access: Option<Value>,
    /// The id or key of the role the new role is based on, whose permissions its members have too; left out or null: none.
    #[schema(value_type = Option<String>)]
    pub based_on: Option<Value>,
    /// The networks (`203.0.113.0/24`) or single addresses its people and tokens may come from, at most 100; left out, any address.
    #[schema(value_type = Option<Vec<String>>)]
    pub ip_allow: Option<Value>,
    /// Read only to refuse it: superuser is not a setting (issue #508). Present whenever the body names the field,
    /// also as `null`, so `POST` refuses what `PATCH` refuses.
    #[serde(rename = "is_superuser", deserialize_with = "named")]
    #[schema(ignore)]
    pub superuser_given: Option<Value>,
}

impl NewRoleBody {
    /// The new role the body asks for; a body that names `is_superuser` is refused.
    pub fn new_role(self) -> ApiResult<NewRole> {
        no_superuser(self.superuser_given.is_some())?;
        Ok(NewRole {
            name: text("name", self.name.as_ref())?.unwrap_or_default(),
            description: text("description", self.description.as_ref())?.unwrap_or_default(),
            admin_access: switch("admin_access", self.admin_access.as_ref())?.unwrap_or(true),
            based_on: based_on(self.based_on.as_ref())?.flatten(),
            ip_allow: address_list(self.ip_allow.as_ref())?.unwrap_or_default(),
        })
    }
}

/// A field the body names, whatever its value (`null` included).
fn named<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

/// The refusal of a body that tries to make a role a superuser: only the built-in Administrator role is one.
fn no_superuser(given: bool) -> ApiResult<()> {
    if given {
        return Err(ApiError::field(
            "is_superuser",
            "Superuser is not a setting. To make someone an administrator, add them to the Administrator role.",
        ));
    }
    Ok(())
}

/// The text `field` of a new role or a change; None when it is left out or `null`. Anything but a text is refused, so no mistyped
/// value is answered as saved.
fn text(field: &str, given: Option<&Value>) -> ApiResult<Option<String>> {
    match given {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(ApiError::field(field, "Must be a text.")),
    }
}

/// The switch `field` of a new role or a change; None when it is left out or `null`. Anything but true and false is refused, so a
/// mistyped "off" is never answered as saved.
fn switch(field: &str, given: Option<&Value>) -> ApiResult<Option<bool>> {
    match given {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(on)) => Ok(Some(*on)),
        Some(_) => Err(ApiError::field(field, "Must be true or false.")),
    }
}

/// The base of a new role or a change (issue #1198): None when it is left out, and `null` is no base. Anything but a text is refused, so
/// no mistyped value is answered as saved.
fn based_on(given: Option<&Value>) -> ApiResult<Option<Option<String>>> {
    match given {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(role)) => Ok(Some(Some(role.clone()))),
        Some(_) => Err(ApiError::field(
            "based_on",
            "Must be the id or key of a role, or null.",
        )),
    }
}

/// The address list `ip_allow` of a new role or a change; None when it is left out or `null`. Anything but a list of texts is refused, in
/// the same words for both (issue #1387); what the texts have to be is checked by `headla_access::check_list`.
fn address_list(given: Option<&Value>) -> ApiResult<Option<Vec<String>>> {
    Option::deserialize(given.unwrap_or(&Value::Null))
        .map_err(|_| ApiError::field("ip_allow", "Must be a list of networks or addresses."))
}

/// `PATCH /roles/:id` (an empty `key` removes the key); a body that names `is_superuser` is refused.
pub fn role_patch(v: &Value) -> ApiResult<RolePatch> {
    no_superuser(v.get("is_superuser").is_some())?;
    Ok(RolePatch {
        name: text("name", v.get("name"))?,
        key: text("key", v.get("key"))?,
        description: text("description", v.get("description"))?,
        require_two_factor: switch("require_two_factor", v.get("require_two_factor"))?,
        admin_access: switch("admin_access", v.get("admin_access"))?,
        based_on: based_on(v.get("based_on"))?,
        ip_allow: address_list(v.get("ip_allow"))?,
    })
}

/// `patch` with the words of the built-in role `saved` (the look-up of the role it changes) that the admin shows translated
/// turned back into their English source, so they keep following the language of each reader (review of #239). A role that
/// is not there (the look-up refuses it) is left to the change, which refuses it too; any other failed look-up is passed on,
/// so a translation is never saved in place of the English words.
pub fn saved_words(mut patch: RolePatch, saved: ApiResult<&Role>) -> ApiResult<RolePatch> {
    use headla_core::i18n::builtin::{role_source, RoleText};
    let role = match saved {
        Ok(role) => role,
        Err(ApiError::NotFound(_)) => return Ok(patch),
        Err(e) => return Err(e),
    };
    patch.name = patch.name.map(|n| role_source(role, RoleText::Name, &n));
    patch.description = patch
        .description
        .map(|d| role_source(role, RoleText::Description, &d));
    Ok(patch)
}

/// The filter of `GET /permissions` and `GET /policies` as the OpenAPI document describes it. Only a description: [`holder_of`] reads it.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HolderQueryParams {
    /// Only the entries of this role (its id or key) or access policy (its id); one that does not exist has none.
    pub role: Option<String>,
}

/// The `role` of the query string: whose grants or row policies are asked for.
pub fn holder_of(pairs: &[(String, String)]) -> Option<&str> {
    let role = pairs.iter().find(|(key, _)| key == "role");
    role.map(|(_, holder)| holder.as_str())
}

/// `POST /permissions`: role (an access policy by its id too; default anon), collection, privilege, effect (default allow), columns, presets.
#[derive(Deserialize, Debug, utoipa::ToSchema)]
pub struct GrantBody {
    /// The role (its id or key) or the access policy (its id) that holds the grant.
    #[serde(default = "anon")]
    pub role: String,
    #[serde(default)]
    pub collection: String,
    #[serde(default)]
    pub privilege: String,
    #[serde(default = "allow")]
    pub effect: String,
    #[serde(default)]
    pub columns: Option<Vec<String>>,
    /// The fields the server fills in when a write leaves them out, each with its value: a fixed one, `{"_fn": "auth.uid"}` or
    /// `{"_fn": "now"}`. Only for a grant that allows `insert` or `update` on a collection, at most 50. Left out: the grant that is
    /// replaced keeps its presets; `null` or `{}`: it has none.
    #[serde(default, deserialize_with = "headla_wire::nullable::nullable")]
    #[schema(value_type = Option<Object>)]
    pub presets: Option<Option<Map<String, Value>>>,
}

impl GrantBody {
    /// The grant the body asks for.
    pub fn asked(&self) -> GrantRequest<'_> {
        GrantRequest {
            role: &self.role,
            collection: &self.collection,
            privilege: &self.privilege,
            effect: Some(&self.effect),
            columns: self.columns.clone(),
            presets: self.presets.clone(),
        }
    }
}

fn anon() -> String {
    ANON_ROLE.into()
}

fn allow() -> String {
    "allow".into()
}

#[cfg(test)]
#[path = "dto_tests.rs"]
mod tests;
