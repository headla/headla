//! The SQL of the access policies (issue #1118): rows of `headla_roles` of the kind `policy`. Every statement names the kind, so
//! none of them reaches a role. The grants and row policies of a policy go with it (`ON DELETE CASCADE`).

use super::roles::PolicyDelete;
use crate::repositories::shared::rows::{audited_change, audited_insert, change_and_commit};
use crate::{commit, db_err, Db};
use headla_core::{AccessPolicy, AccessPolicyPatch, ApiError, ApiResult, Audit, RolePolicy};
use sqlx::Postgres;

const INSERT: &str =
    "INSERT INTO headla_roles (id, name, description, kind) VALUES ($1, $2, $3, 'policy')";
/// Every name in a `COALESCE` is the stored value, read under the lock of the row (issue #1180).
const UPDATE: &str =
    "UPDATE headla_roles SET name = COALESCE($2, name), description = COALESCE($3, description)
    WHERE id = $1 AND kind = 'policy' RETURNING id, name, description";
const DELETE: &str = "DELETE FROM headla_roles WHERE id = $1 AND kind = 'policy'";
/// Holds the policy's row until the transaction ends: a role that is given the policy meanwhile (its key check needs a share lock on
/// the row) waits, so none gets it between the look at its roles and the delete, which would take the link away with the policy.
const HOLD: &str = "SELECT id FROM headla_roles WHERE id = $1 AND kind = 'policy' FOR UPDATE";
/// The names of the roles that have a policy.
const HELD_BY: &str =
    "SELECT r.name FROM headla_role_policies rp JOIN headla_roles r ON r.id = rp.role_id
    WHERE rp.policy_id = $1 ORDER BY r.name";
const ATTACH: &str =
    "INSERT INTO headla_role_policies (role_id, policy_id) VALUES ($1, $2) ON CONFLICT DO NOTHING";
const DETACH: &str = "DELETE FROM headla_role_policies WHERE role_id = $1 AND policy_id = $2";

pub(super) async fn insert(db: &Db, p: &AccessPolicy, audit: &Audit) -> ApiResult<()> {
    let new = sqlx::query(INSERT)
        .bind(&p.id)
        .bind(&p.name)
        .bind(&p.description);
    audited_insert(db, new, audit).await
}

/// The policy as stored after the change, or None when there is none with the id (nothing is written).
pub(super) async fn update(
    db: &Db,
    id: &str,
    patch: &AccessPolicyPatch,
    audit: &Audit,
) -> ApiResult<Option<AccessPolicy>> {
    let mut tx = db.begin().await?;
    let saved: Option<(String, String, String)> = sqlx::query_as(UPDATE)
        .bind(id)
        .bind(&patch.name)
        .bind(&patch.description)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let Some((id, name, description)) = saved else {
        return Ok(None);
    };
    commit(tx, audit).await?;
    Ok(Some(AccessPolicy {
        id,
        name,
        description,
    }))
}

pub(super) async fn delete(db: &Db, id: &str, audit: &Audit) -> ApiResult<PolicyDelete> {
    let mut tx = db.begin_in_turn().await?;
    sqlx::query(HOLD)
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let roles = sqlx::query_scalar::<Postgres, String>(HELD_BY)
        .bind(id)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    if !roles.is_empty() {
        return Ok(PolicyDelete::InUse(roles));
    }
    let gone = sqlx::query(DELETE).bind(id);
    let done = change_and_commit(tx, gone, audit, |e| db_err(e, true)).await?;
    Ok(if done {
        PolicyDelete::Deleted
    } else {
        PolicyDelete::Missing
    })
}

/// Store the link; false when it was there already (nothing is written). The service checked which of the two ids is a role and which a
/// policy, and that never changes: the foreign keys refuse only one that another request removed meanwhile.
pub(super) async fn attach(db: &Db, link: &RolePolicy, audit: &Audit) -> ApiResult<bool> {
    let new = sqlx::query(ATTACH)
        .bind(&link.role_id)
        .bind(&link.policy_id);
    let one_is_gone = |e: sqlx::Error| {
        let refused = e.as_database_error();
        if refused.is_some_and(|d| d.is_foreign_key_violation()) {
            ApiError::not_found("The role or the access policy doesn't exist any more.")
        } else {
            db_err(e, true)
        }
    };
    change_and_commit(db.begin().await?, new, audit, one_is_gone).await
}

/// Remove the link; false when there was none (nothing is written).
pub(super) async fn detach(db: &Db, link: &RolePolicy, audit: &Audit) -> ApiResult<bool> {
    let old = sqlx::query(DETACH)
        .bind(&link.role_id)
        .bind(&link.policy_id);
    audited_change(db, old, audit).await
}
