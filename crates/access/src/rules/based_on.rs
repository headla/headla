//! Which role a role may be based on (issue #1198), checked before a base is stored. What a base gives is read by
//! `Snapshot::base_chain`.

use super::address::locks_out;
use headla_core::items::told;
use headla_core::{ApiError, ApiResult, Caller, Role, Snapshot};

/// The id of the role `base` names (an id or a key), when `caller` may base `role` on it. Refused, at the field `based_on`: a base of the
/// public role, the signed-in role or an administrator role, one of these as the base, a role that does not exist, the role itself,
/// a base that is based on `role`, directly or through others, and a base whose address list, or that of a role it is based on, would
/// lock out a `caller` who holds `role` or one based on it (issue #1387).
pub fn check_base(snap: &Snapshot, role: &Role, base: &str, caller: &Caller) -> ApiResult<String> {
    let refuse = |why: String| Err(ApiError::field("based_on", why));
    if stands_alone(role) {
        return refuse(
            "The public role, the signed-in role and the Administrator role can't have a base."
                .into(),
        );
    }
    let Some(base) = snap.role(base) else {
        return refuse(format!("Role \"{base}\" doesn't exist.", base = told(base)));
    };
    if base.id == role.id {
        return refuse("A role can't be based on itself.".into());
    }
    if stands_alone(base) {
        return refuse(format!(
            "A role can't be based on \"{}\".",
            told(&base.name)
        ));
    }
    if snap.base_chain(&base.id).contains(&role.id) {
        return refuse(format!(
            "\"{}\" is already based on \"{}\", so this would make a loop.",
            told(&base.name),
            told(&role.name)
        ));
    }
    if locks_out(snap, base, role, caller) {
        return refuse(format!(
            "\"{}\" can't be used from the address you use now: you hold this role, or one based on it, and would lock yourself out.",
            told(&base.name)
        ));
    }
    Ok(base.id.clone())
}

/// A role that neither has a base nor is one: its rights are fixed by Headla.
fn stands_alone(role: &Role) -> bool {
    role.built_in() || role.is_superuser || role.is_administrator()
}

#[cfg(test)]
#[path = "based_on_tests.rs"]
mod tests;
