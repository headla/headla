//! The names of roles and access policies (issue #1118): one name is given once among both, in any case.

use headla_access::Access;
use headla_core::items::told;
use headla_core::*;

/// `name` as [`check_access_name`] answers it. Refused too when a role or a policy other than the one with the id `except` has it.
fn checked(a: &Access, name: &str, except: Option<&str>, needed: ApiError) -> ApiResult<String> {
    let name = check_access_name(name, needed)?;
    let taken = |id: &str, other: &str| Some(id) != except && other.eq_ignore_ascii_case(&name);
    let kind = if a.roles.iter().any(|r| taken(&r.id, &r.name)) {
        "Role"
    } else if a.policies.iter().any(|p| taken(&p.id, &p.name)) {
        "Access policy"
    } else {
        return Ok(name);
    };
    Err(ApiError::not_unique(format!(
        "{kind} \"{name}\" already exists.",
        name = told(&name)
    )))
}

/// The name of a new role, or the new name of the role `of`. The name it already has is not checked again: an older project can hold
/// two roles whose names differ only in case or a name longer than a new one may be, and a form sends the name with every change.
pub(super) fn of_role(a: &Access, name: &str, of: Option<&Role>) -> ApiResult<String> {
    if of.is_some_and(|r| r.name == name) {
        return Ok(name.to_string());
    }
    let needed = ApiError::invalid_payload("A role needs a name.");
    checked(a, name, of.map(|r| r.id.as_str()), needed)
}

/// The name of a new access policy, or the new name of the policy `of`. The name it already has is not checked again, as for a role.
pub(super) fn of_policy(a: &Access, name: &str, of: Option<&AccessPolicy>) -> ApiResult<String> {
    if of.is_some_and(|p| p.name == name) {
        return Ok(name.to_string());
    }
    let needed = ApiError::field("name", "An access policy needs a name.");
    checked(a, name, of.map(|p| p.id.as_str()), needed)
}
