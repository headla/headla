//! Applying the one password policy ([`headla_core::password_policy`]) wherever a password is
//! set: the first-run setup, an account made or changed by an administrator, a person's own
//! change, a reset link and an invite link all call [`check`], so the rules cannot differ.
//!
//! What the services add to the pure policy:
//!
//! * which length applies: an account without two-factor sign-in needs the project's
//!   `password_min_length` (15 or more), one with it, or whose role requires it, needs 12
//!   (NIST SP 800-63B-4 section 3.1.1.2; issue #66, option a);
//! * the context words, from the project's name and the person;
//! * the breached-password check, when the project turned it on and after every other rule
//!   passed (no outbound call for a password that is refused anyway).

use crate::auth::breach::is_breached;
use crate::shared::context::Context;
use headla_core::*;

/// The person a password is for.
#[derive(Debug, Clone, Copy, Default)]
pub struct PasswordFor<'a> {
    pub email: &'a str,
    pub first_name: &'a str,
    pub last_name: &'a str,
    /// Two-factor sign-in is on, or a role of the person requires it.
    pub two_factor: bool,
}

impl<'a> PasswordFor<'a> {
    /// An account that exists; `two_factor` as [`two_factor_applies`] says.
    pub fn of(user: &'a User, two_factor: bool) -> PasswordFor<'a> {
        PasswordFor {
            email: &user.email,
            first_name: &user.first_name,
            last_name: &user.last_name,
            two_factor,
        }
    }
}

/// Does `roles` (role ids) include one that requires two-factor sign-in?
pub async fn roles_require_two_factor(ctx: &Context, roles: &[String]) -> ApiResult<bool> {
    Ok(ctx.access().await?.requires_two_factor(roles))
}

/// Two-factor sign-in is on for `user`, or a role of theirs requires it (so it will be).
pub async fn two_factor_applies(ctx: &Context, user: &User) -> ApiResult<bool> {
    if user.totp_enabled {
        return Ok(true);
    }
    let access = ctx.access().await?;
    let roles = access.caller_for(&user.id).roles;
    Ok(access.requires_two_factor(&roles))
}

/// How long a password for `who` has to be under `settings`.
pub fn required(settings: &Settings, who: &PasswordFor) -> usize {
    required_length(settings.password_min_length as usize, who.two_factor)
}

/// The policy for a new password of `who`, then, if the project asks for it, the breach check.
pub async fn check(
    ctx: &Context,
    settings: &Settings,
    password: &str,
    who: &PasswordFor<'_>,
) -> ApiResult<()> {
    let context = PolicyContext {
        project_name: &settings.project_name,
        email: who.email,
        first_name: who.first_name,
        last_name: who.last_name,
    };
    check_password(password, required(settings, who), &context)?;
    if !settings.check_breached_passwords {
        return Ok(());
    }
    match is_breached(ctx.breach.as_ref(), password).await {
        Ok(true) => Err(ApiError::field(
            "password",
            "This password has appeared in a data breach. Choose another.",
        )),
        Ok(false) => Ok(()),
        Err(why) => {
            tracing::warn!(reason = %why, "the breached-password check could not run; the password is allowed");
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "password_check_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "password_breach_tests.rs"]
pub(crate) mod breach_tests;
