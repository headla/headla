//! Requiring two-factor sign-in for a role.

use super::RoleService;
use crate::users::account_of;
use headla_core::*;

impl RoleService {
    /// Requiring two-factor sign-in for a role the caller holds, or that a role of theirs is based on (issue #1197), before they
    /// have set it up themselves, would lock them out of everything but the setup: refuse it. `on` is also a base that requires it
    /// (issue #1198), because its rule binds the members of `r`. The rule never limits a caller who is no person: an API token
    /// could not set it up either, so it is not asked to (issue #1346).
    pub(super) async fn check_two_factor_rule(
        &self,
        r: &Role,
        on: bool,
        acc: &Caller,
    ) -> ApiResult<()> {
        let Some(person) = acc.user.as_deref() else {
            return Ok(());
        };
        let binds_caller = acc.roles.contains(&r.id) || acc.held.contains(&r.id);
        if !on || r.require_two_factor || !binds_caller {
            return Ok(());
        }
        let own = account_of(&*self.users, person).await?;
        if own.is_some_and(|u| u.totp_enabled) {
            return Ok(());
        }
        Err(ApiError::conflict(
            "Set up two-factor sign-in for your own account first: you hold this role, or a role based on it.",
        ))
    }
}
