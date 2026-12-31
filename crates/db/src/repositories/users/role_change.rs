//! A change of a person is saved only against the roles it was checked against: a change of their roles (issue #1106) and a change
//! of their account (issue #1122). Who may make it is decided from the roles the person had when the request read them; when another
//! request changed them since, that decision no longer holds, so the write is refused.

use crate::{db_err, Tx};
use headla_core::{roles_changed_meanwhile, ApiResult};
use sqlx::Postgres;

/// The role ids a person holds, in the order every reader gets them. An access policy is no role, so a planted membership of one
/// is left out (issue #1118).
pub(super) const HELD: &str =
    "SELECT ur.role_id FROM headla_user_roles ur JOIN headla_roles r ON r.id = ur.role_id
    WHERE ur.user_id = $1 AND r.kind = 'role' ORDER BY ur.role_id";

/// The roles a write to a person's account was checked against. The check gives it and the write takes it, so no write that needs
/// the comparison can leave it out.
#[must_use = "give it to the write it allows, which refuses when the roles are others by then"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// Whatever roles the person holds, the write is allowed: an administrator makes it, or the person themselves.
    AnyRoles,
    /// The write is allowed only while the person holds exactly these roles, as `UserRepository::roles` gave them.
    Roles(Vec<String>),
}

/// What a save of a person has to do with their roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleChange<'a> {
    /// The roles the change was checked against, as `UserRepository::roles` gave them.
    pub checked: &'a [String],
    /// The roles the person has after the change; None leaves them as they are.
    pub new: Option<&'a [String]>,
}

/// Lock the row of the person `id` until `tx` ends, and refuse (409) when they no longer have the roles of `checked`. Call it before
/// the write. A change of roles writes the same row, so it comes before the comparison or waits for the write. The lock is the one of
/// a plain update: a session made for the person meanwhile does not wait, a link does (issue #1390).
pub(crate) async fn hold_as_checked(tx: &mut Tx, id: &str, checked: &Checked) -> ApiResult<()> {
    let Checked::Roles(roles) = checked else {
        return Ok(());
    };
    hold(tx, id).await?;
    still_as_checked(tx, id, roles).await
}

/// Lock the row of the person `id` until `tx` ends, with the lock of a plain update: another change of the person that locks or
/// writes the row waits until then.
pub(crate) async fn hold(tx: &mut Tx, id: &str) -> ApiResult<()> {
    sqlx::query("SELECT id FROM headla_users WHERE id = $1 FOR NO KEY UPDATE")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
}

/// Refused (409) when the person `id` no longer has the roles `checked`. The caller has written the
/// person's row in `tx`, which locks it, so another change of their roles waits until this one ends.
pub(super) async fn still_as_checked(tx: &mut Tx, id: &str, checked: &[String]) -> ApiResult<()> {
    let held = sqlx::query_scalar::<Postgres, String>(HELD)
        .bind(id)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    if held != checked {
        return Err(roles_changed_meanwhile());
    }
    Ok(())
}
