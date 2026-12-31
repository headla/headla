//! The role a role is based on (issue #1198): who may set it, and that a base is not deleted. Which role may be a base is
//! `headla_access::check_base`; what the log keeps of it is read in the transaction of the save (`headla_db::RoleRepository`, issue #1387).

use headla_access::{check_base, Access};
use headla_core::items::told_names;
use headla_core::*;

/// The base `role` gets from a change by `acc`: `asked` is an id or a key, or None to clear it. A base gives the members more access,
/// so it needs the right a grant needs, also for a new role.
pub(super) fn base_for(
    a: &Access,
    role: &Role,
    asked: Option<&str>,
    acc: &Caller,
) -> ApiResult<Option<String>> {
    a.require(acc, "headla:roles", "update")?;
    asked.map(|base| check_base(a, role, base, acc)).transpose()
}

/// Refuse to delete a role that others are based on, with their names.
pub(super) fn is_no_base(a: &Access, id: &str) -> ApiResult<()> {
    let based = a.roles.iter().filter(|r| r.based_on.as_deref() == Some(id));
    let names: Vec<&str> = based.map(|r| r.name.as_str()).collect();
    if names.is_empty() {
        return Ok(());
    }
    Err(ApiError::conflict(format!(
        "This role can't be deleted: other roles are based on it ({}).",
        told_names(&names)
    )))
}

#[cfg(test)]
#[path = "base_tests.rs"]
mod tests;
