//! The two writes of a whole person: a new one, and the one save of a stored one (its fields, roles and token version in one transaction).

use super::basis::Basis;
use super::person_change::{self, PersonChange};
use super::raise::{self, Raise, Saved};
use super::role_change::{still_as_checked, RoleChange};
use super::user::email_taken;
use crate::repositories::access::administrators;
use crate::{commit, db_err, Db, Tx};
use headla_core::*;

async fn set_roles(tx: &mut Tx, id: &str, roles: &[String]) -> ApiResult<()> {
    sqlx::query("DELETE FROM headla_user_roles WHERE user_id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    for r in roles {
        sqlx::query("INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(r)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_err(e, true))?;
    }
    Ok(())
}

/// Store the new person `u` with `roles`.
pub(super) async fn insert(db: &Db, u: &User, roles: &[String], audit: Audit) -> ApiResult<()> {
    let mut tx = db.begin().await?;
    // The token version is never bound: only a raise changes it (`super::raise`).
    sqlx::query("INSERT INTO headla_users (id, email, first_name, last_name, password_hash, status, email_verified) VALUES ($1, $2, $3, $4, $5, $6, $7)")
        .bind(&u.id)
        .bind(&u.email)
        .bind(&u.first_name)
        .bind(&u.last_name)
        .bind(&u.password_hash)
        .bind(&u.status)
        .bind(u.email_verified)
        .execute(&mut *tx)
        .await
        .map_err(email_taken(&u.email))?;
    set_roles(&mut tx, &u.id, roles).await?;
    commit(tx, &audit).await
}

/// The one save of a person; None when there is no such person, or they are not as `basis` says.
pub(super) async fn save(
    db: &Db,
    (change, basis): (&PersonChange<'_>, Option<Basis<'_>>),
    roles: Option<RoleChange<'_>>,
    raise: Raise<'_>,
    audit: Audit,
) -> ApiResult<Option<Saved>> {
    let mut tx = db.begin().await?;
    let before = administrators::hold(&mut tx).await?;
    if !person_change::write(&mut tx, change, basis).await? {
        return Ok(None);
    }
    let saved = raise::apply(&mut tx, change.id, raise).await?;
    if let Some(roles) = roles {
        still_as_checked(&mut tx, change.id, roles.checked).await?;
        if let Some(new) = roles.new {
            set_roles(&mut tx, change.id, new).await?;
        }
    }
    administrators::still_one(&mut tx, before).await?;
    commit(tx, &audit).await?;
    Ok(Some(saved))
}
