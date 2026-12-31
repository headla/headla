//! RoleService row policies: USING / CHECK filters compiled to `CREATE POLICY`.

use super::RoleService;
use crate::shared::crud::CrudService;
use headla_access::RowPolicyDraft;
use headla_core::*;
use headla_db::query::condition_sql;
use headla_db::RoleRepository;
use serde_json::Value;
use std::sync::Arc;

impl RoleService {
    pub async fn row_policies(&self, acc: &Caller) -> ApiResult<Vec<RowPolicy>> {
        let a = self.require(acc, "headla:roles", "select").await?;
        Ok(a.row_policies.clone())
    }

    /// [`RoleService::row_policies`], only those of the role (id or key) or access policy (id) `holder`, when one is given.
    pub async fn row_policies_of(
        &self,
        holder: Option<&str>,
        acc: &Caller,
    ) -> ApiResult<Vec<RowPolicy>> {
        let list = self.row_policies(acc).await?;
        self.held_by(holder, list, |p| &p.role_id).await
    }

    /// A row policy by id, after a change.
    pub async fn row_policy(&self, id: i64) -> ApiResult<RowPolicy> {
        let a = self.access().await?;
        a.row_policies
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(ApiError::forbidden)
    }

    /// Create (id None) or change a row policy, then rebuild the database policies.
    pub async fn save_row_policy(
        &self,
        id: Option<i64>,
        body: &Value,
        acc: &Caller,
    ) -> ApiResult<i64> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let d = RowPolicyDraft::from_body(&a, id, body)?;
        for e in [&d.using, &d.check].into_iter().flatten() {
            condition_sql(&a, &d.collection, e)
                .map_err(|err| ApiError::invalid_payload(err.to_string()))?;
        }
        let p = RowPolicy {
            id: id.unwrap_or(0),
            role_id: d.role,
            collection: d.collection,
            privilege: d.privilege,
            name: d.name,
            using_expr: d.using,
            check_expr: d.check,
        };
        let audit = match id {
            Some(i) => Audit::new(acc, "update", "row_policies", i.to_string()),
            None => Audit::new_item(acc, "create", "row_policies"),
        };
        let save = |roles: Arc<dyn RoleRepository>| async move {
            roles.save_row_policy(id, &p, audit).await
        };
        self.save(save).await?.with_policies()
    }

    /// Delete a row policy. Its log entry keeps the role in `before`, so the role's changes still list it once the policy is gone.
    pub async fn delete_row_policy(&self, id: i64, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let mut audit = Audit::new(acc, "delete", "row_policies", id.to_string());
        let role = a
            .row_policies
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.role_id.clone());
        audit.before = role.map(|r| serde_json::json!({ "role_id": r }));
        let delete = |roles: Arc<dyn RoleRepository>| async move {
            let deleted = roles.delete_row_policy(id, audit).await?;
            deleted.then_some(()).ok_or_else(ApiError::forbidden)
        };
        self.save(delete).await?.with_policies()
    }
}
