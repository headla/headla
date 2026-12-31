//! The fields of a user change: what everyone may change about themselves (names, and an email
//! address only for a user manager), the rules of a new password set by an administrator, and the
//! fields only user managers may change.

use super::membership::{check_roles, same};
use super::{UserPatch, UserService};
use crate::auth::hash_password;
use crate::auth::password_check::{check, two_factor_applies, PasswordFor};
use crate::shared::address::normalize_email;
use headla_access::Access;
use headla_core::*;

impl UserService {
    /// Apply the fields everyone may change about themselves (`own`: the caller is this person). A
    /// password (once its rules are checked) and an email address are only changed here by someone
    /// who manages users: people change their own from their account page, which asks for their password.
    pub(super) async fn apply_own(&self, u: &mut User, p: &UserPatch, own: bool) -> ApiResult<()> {
        if let Some(password) = &p.password {
            if own {
                return Err(ApiError::field(
                    "password",
                    "Change your own password from your account page: it asks for the current password.",
                ));
            }
            self.check_new_password(password, u).await?;
        }
        if let Some(s) = &p.first_name {
            u.first_name = check_person_name("first_name", s)?;
        }
        if let Some(s) = &p.last_name {
            u.last_name = check_person_name("last_name", s)?;
        }
        if let Some(s) = &p.email {
            let email = normalize_email(s)?;
            if own && email != u.email {
                return Err(ApiError::field(
                    "email",
                    "Change your email address from your account page: it asks for your password \
                     and confirms the new address first.",
                ));
            }
            u.email = email;
        }
        if let Some(s) = &p.password {
            u.password_hash = hash_password(s).await?;
        }
        Ok(())
    }

    /// The rules for a new password that an administrator sets for `old`.
    async fn check_new_password(&self, password: &str, old: &User) -> ApiResult<()> {
        let two_factor = two_factor_applies(&self.ctx, old).await?;
        let who = PasswordFor::of(old, two_factor);
        check(&self.ctx, &self.settings.get().await?, password, &who).await
    }

    /// Apply the fields only user managers may change to `u`, who has the roles `present`; returns the new roles, which `acc` needs
    /// the right to give and take; None when the change leaves the roles as they are, so none are written (issue #1106).
    pub(super) fn apply_managed(
        (a, acc): (&Access, &Caller),
        present: &[String],
        u: &mut User,
        p: &UserPatch,
    ) -> ApiResult<Option<Vec<String>>> {
        let roles = match &p.roles {
            Some(roles) => Some(check_roles(a, acc, present, roles)?),
            None => None,
        };
        if let Some(s) = &p.status {
            check_user_status(s)?;
            u.status = s.clone();
        }
        Ok(roles.filter(|new| !same(present, new)))
    }
}
