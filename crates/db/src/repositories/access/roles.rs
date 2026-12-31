//! The role repository: roles, their members, access policies, grants and row policies.

use super::role_save::{self, base_err, Logged};
use super::{access_policies, administrators, grants, still_there};
use crate::repositories::model::snapshot::read_snapshot;
use crate::repositories::users::raise::{self, Raised};
use crate::{commit, db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use sqlx::Postgres;

/// What became of an access policy that was to be deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDelete {
    Deleted,
    /// There is none with the id; nothing is written.
    Missing,
    /// The roles with these names have it; nothing is written (issue #1368).
    InUse(Vec<String>),
}

#[async_trait]
pub trait RoleRepository: Send + Sync {
    /// Insert a role with its id, or update it (the key included); never its superuser flag. A role that is there keeps its address
    /// list when `r` has none. The entry holds the base before and after when it changed.
    async fn upsert(&self, r: &Role, audit: Audit) -> ApiResult<()>;
    /// Save only the values `patch` names (an empty key removes the key); false when there is no role with the id (nothing is written).
    /// The entry of a change that names the address list holds the list before and after, and that of a changed base the base; both are
    /// read in the transaction of the change (issue #1387).
    async fn update(&self, id: &str, patch: &RolePatch, audit: Audit) -> ApiResult<bool>;
    /// Remove a role and raise the token version of each of its members in the same transaction, which ends their
    /// sessions (#575); refused (409), and undone, when it leaves no active administrator. Returns the raised members.
    async fn delete(&self, id: &str, audit: Audit) -> ApiResult<Vec<Raised>>;
    /// User ids holding the role.
    async fn members(&self, id: &str) -> ApiResult<Vec<String>>;
    /// Save the grant for (role, collection, privilege); `effect` None removes it. One that is there keeps its id, which is its place
    /// among the grants whose presets fill the same field (issue #1309). `presets` says whether the
    /// presets are those of `g` or those that are stored at that moment (issue #1411). When the old or the new one has presets, the
    /// entry `audit` gets those before and after. A grant that names a key renamed meanwhile is refused (400).
    async fn replace_grant(
        &self,
        g: &Grant,
        effect: Option<&str>,
        presets: PresetSource,
        audit: Audit,
    ) -> ApiResult<Option<i64>>;
    /// Insert (`p.id` None) or update a row policy; returns its id. A condition that names a field renamed
    /// meanwhile is refused (400), and an update of a row policy deleted meanwhile like one of a missing id (403).
    async fn save_row_policy(&self, id: Option<i64>, p: &RowPolicy, audit: Audit)
        -> ApiResult<i64>;
    /// Remove a row policy; false when there was none (nothing is written).
    async fn delete_row_policy(&self, id: i64, audit: Audit) -> ApiResult<bool>;
    /// Store a new access policy with its id.
    async fn insert_access_policy(&self, p: &AccessPolicy, audit: Audit) -> ApiResult<()>;
    /// Save only the values `patch` names and answer the policy as stored; None when there is none with the id (nothing is written).
    async fn update_access_policy(
        &self,
        id: &str,
        patch: &AccessPolicyPatch,
        audit: Audit,
    ) -> ApiResult<Option<AccessPolicy>>;
    /// Remove an access policy with its grants and row policies, unless a role has it.
    async fn delete_access_policy(&self, id: &str, audit: Audit) -> ApiResult<PolicyDelete>;
    /// Attach an access policy to a role; false when it was attached already (nothing is written). 404 when either is gone.
    async fn attach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool>;
    /// Detach an access policy from a role; false when it was not attached (nothing is written).
    async fn detach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool>;
}

#[derive(Debug)]
pub struct PgRoleRepository {
    pub db: Db,
}

const POLICY_UPDATE: &str =
    "UPDATE headla_row_policies SET role_id = $2, collection = $3, privilege = $4, name = $5,
    using_expr = $6, check_expr = $7 WHERE id = $1 RETURNING id";
const POLICY_INSERT: &str =
    "INSERT INTO headla_row_policies (role_id, collection, privilege, name, using_expr, check_expr)
    VALUES ($1, $2, $3, $4, $5, $6) RETURNING id";
/// Holds the role's row until the transaction ends: a membership added meanwhile (its key check needs a share lock on the
/// row) waits, so no one joins the role between raising its members and removing it.
const HOLD_ROLE: &str = "SELECT id FROM headla_roles WHERE id = $1 FOR UPDATE";
/// The members whose token version is raised before the delete removes the memberships (#575).
const MEMBERS: &str = "SELECT user_id FROM headla_user_roles WHERE role_id = $1";
const DELETE: &str = "DELETE FROM headla_roles WHERE id = $1";

#[async_trait]
impl RoleRepository for PgRoleRepository {
    async fn upsert(&self, r: &Role, audit: Audit) -> ApiResult<()> {
        let list = (!r.ip_allow.is_empty()).then_some(r.ip_allow.as_slice());
        let q = sqlx::query(role_save::UPSERT)
            .bind(&r.id)
            .bind(r.key.as_deref())
            .bind(&r.name)
            .bind(&r.description)
            .bind(r.require_two_factor)
            .bind(r.admin_access)
            .bind(list)
            .bind(r.based_on.as_deref());
        let base = Some(r.based_on.as_deref());
        let saved = role_save::save(&self.db, q, &r.id, Logged { list, base }, audit).await;
        saved.map(|_| ())
    }

    async fn update(&self, id: &str, patch: &RolePatch, audit: Audit) -> ApiResult<bool> {
        let base = patch.based_on.as_ref().map(Option::as_deref);
        let q = sqlx::query(role_save::UPDATE)
            .bind(id)
            .bind(&patch.key)
            .bind(&patch.name)
            .bind(&patch.description)
            .bind(patch.require_two_factor)
            .bind(patch.admin_access)
            .bind(&patch.ip_allow)
            .bind(base.is_some())
            .bind(base.flatten());
        let list = patch.ip_allow.as_deref();
        role_save::save(&self.db, q, id, Logged { list, base }, audit).await
    }

    async fn delete(&self, id: &str, audit: Audit) -> ApiResult<Vec<Raised>> {
        let mut tx = self.db.begin_in_turn().await?;
        let before = administrators::hold(&mut tx).await?;
        let fail = |e| db_err(e, true);
        sqlx::query(HOLD_ROLE)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(fail)?;
        let members = sqlx::query_scalar::<Postgres, String>(MEMBERS)
            .bind(id)
            .fetch_all(&mut **tx)
            .await
            .map_err(fail)?;
        let raised = raise::raise(&mut tx, &members).await?;
        sqlx::query(DELETE)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(|e| base_err(e, ApiError::conflict("Another role is based on this role.")))?;
        administrators::still_one(&mut tx, before).await?;
        commit(tx, &audit).await?;
        Ok(raised)
    }

    async fn members(&self, id: &str) -> ApiResult<Vec<String>> {
        sqlx::query_scalar::<Postgres, String>(
            "SELECT user_id FROM headla_user_roles WHERE role_id = $1 ORDER BY user_id",
        )
        .bind(id)
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))
    }

    async fn replace_grant(
        &self,
        g: &Grant,
        effect: Option<&str>,
        presets: PresetSource,
        audit: Audit,
    ) -> ApiResult<Option<i64>> {
        grants::replace(&self.db, g, effect, presets, audit).await
    }

    async fn save_row_policy(
        &self,
        id: Option<i64>,
        p: &RowPolicy,
        mut audit: Audit,
    ) -> ApiResult<i64> {
        let mut tx = self.db.begin_in_turn().await?;
        let now = read_snapshot(&mut tx).await?;
        // The row policy was deleted, alone or with its role or collection, while the update waited: the answer for a missing id.
        if id.is_some_and(|id| now.row_policies.iter().all(|r| r.id != id)) {
            return Err(ApiError::forbidden());
        }
        still_there::row_policy(&now, p)?;
        let q = match id {
            Some(i) => sqlx::query_scalar::<Postgres, i64>(POLICY_UPDATE).bind(i),
            None => sqlx::query_scalar::<Postgres, i64>(POLICY_INSERT),
        };
        let new_id = q
            .bind(&p.role_id)
            .bind(&p.collection)
            .bind(&p.privilege)
            .bind(&p.name)
            .bind(&p.using_expr)
            .bind(&p.check_expr)
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| match db_err(e, true) {
                ApiError::NotUnique(_) => ApiError::not_unique(
                    "A row policy with that name already exists for this role and privilege.",
                ),
                other => other,
            })?;
        audit.item.get_or_insert_with(|| new_id.to_string());
        commit(tx, &audit).await?;
        Ok(new_id)
    }

    async fn delete_row_policy(&self, id: i64, audit: Audit) -> ApiResult<bool> {
        let mut tx = self.db.begin_in_turn().await?;
        let done = sqlx::query("DELETE FROM headla_row_policies WHERE id = $1")
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_err(e, true))?;
        if done.rows_affected() == 0 {
            return Ok(false);
        }
        commit(tx, &audit).await.map(|_| true)
    }

    async fn insert_access_policy(&self, p: &AccessPolicy, audit: Audit) -> ApiResult<()> {
        access_policies::insert(&self.db, p, &audit).await
    }

    async fn update_access_policy(
        &self,
        id: &str,
        patch: &AccessPolicyPatch,
        audit: Audit,
    ) -> ApiResult<Option<AccessPolicy>> {
        access_policies::update(&self.db, id, patch, &audit).await
    }

    async fn delete_access_policy(&self, id: &str, audit: Audit) -> ApiResult<PolicyDelete> {
        access_policies::delete(&self.db, id, &audit).await
    }

    async fn attach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool> {
        access_policies::attach(&self.db, link, &audit).await
    }

    async fn detach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool> {
        access_policies::detach(&self.db, link, &audit).await
    }
}
