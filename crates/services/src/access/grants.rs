//! RoleService grants: role or access policy x collection (or system resource) x privilege -> allow / deny.

use super::RoleService;
use crate::shared::clock::now_secs;
use crate::shared::crud::CrudService;
use headla_access::{visible, Access, GrantChange, GrantRequest};
use headla_core::*;
use headla_db::RoleRepository;
use std::sync::Arc;

impl RoleService {
    /// Every grant for role managers, else only the grants the caller holds: those of its own roles, of the roles these are based on
    /// (issue #1128), of the access policies attached to any of them (issue #1327) and the public read grants (issue #744), without
    /// the presets of fields the caller may not read (issue #1310).
    pub async fn grants(&self, acc: &Caller) -> ApiResult<Vec<Grant>> {
        Ok(grants_seen(&*self.access().await?, acc))
    }

    /// The entries of `list` that belong to the role or access policy `holder` names (None: all of them); none when there is no such holder, so the list never
    /// tells a caller whether one exists.
    pub(super) async fn held_by<T>(
        &self,
        holder: Option<&str>,
        mut list: Vec<T>,
        role_id: impl Fn(&T) -> &str,
    ) -> ApiResult<Vec<T>> {
        let Some(holder) = holder else {
            return Ok(list);
        };
        let a = self.access().await?;
        let holder = a.holder(holder);
        list.retain(|entry| holder.is_some_and(|h| h.id == role_id(entry)));
        Ok(list)
    }

    /// [`RoleService::grants`], only those of the role (id or key) or access policy (id) `holder`, when one is given.
    pub async fn grants_of(&self, holder: Option<&str>, acc: &Caller) -> ApiResult<Vec<Grant>> {
        let list = self.grants(acc).await?;
        self.held_by(holder, list, |g| &g.role_id).await
    }

    /// [`RoleService::save_grant`] of a grant whose presets are not mentioned.
    pub async fn set_grant(
        &self,
        role: &str,
        coll: &str,
        privilege: &str,
        effect: Option<&str>,
        columns: Option<Vec<String>>,
        acc: &Caller,
    ) -> ApiResult<Option<i64>> {
        let asked = GrantRequest {
            role,
            collection: coll,
            privilege,
            effect,
            columns,
            presets: None,
        };
        self.save_grant(asked, acc).await
    }

    /// Create or replace the grant for (role or access policy, collection, privilege); `effect` None removes it.
    pub async fn save_grant(
        &self,
        asked: GrantRequest<'_>,
        acc: &Caller,
    ) -> ApiResult<Option<i64>> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let now = i64::try_from(now_secs()).unwrap_or(0);
        let change = GrantChange::check(&a, asked, now)?;
        // Logged by the role's id, also when the caller named the role by its key, so a role's changes can be listed by its id.
        let what = format!("{}:{}:{}", change.role, change.collection, change.privilege);
        let source = match change.presets {
            Some(_) => PresetSource::Given,
            None => PresetSource::Stored,
        };
        let grant = Grant {
            id: 0,
            role_id: change.role,
            collection: change.collection,
            privilege: change.privilege.to_string(),
            effect: change.effect.unwrap_or("").to_string(),
            columns: change.columns,
            presets: change.presets.flatten(),
        };
        let action = if change.effect.is_some() {
            "update"
        } else {
            "delete"
        };
        let audit = Audit::new(acc, action, "grants", what);
        let effect = change.effect;
        let save = |roles: Arc<dyn RoleRepository>| async move {
            roles.replace_grant(&grant, effect, source, audit).await
        };
        self.save(save).await?.with_policies()
    }

    /// A grant by id, after a change.
    pub async fn grant(&self, id: i64) -> ApiResult<Grant> {
        let a = self.access().await?;
        a.grants
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .ok_or_else(ApiError::forbidden)
    }

    /// `DELETE /permissions/:id`.
    pub async fn delete_grant(&self, id: i64, acc: &Caller) -> ApiResult<()> {
        let g = self.grant(id).await?;
        self.set_grant(&g.role_id, &g.collection, &g.privilege, None, None, acc)
            .await
            .map(|_| ())
    }
}

/// The grants of `a` that `acc` sees (see [`RoleService::grants`]).
pub(super) fn grants_seen(a: &Access, acc: &Caller) -> Vec<Grant> {
    let all = a.can(acc, "headla:roles", "select");
    a.grants
        .iter()
        .filter(|g| all || acc.holds_grants_of(&g.role_id, &g.privilege))
        .cloned()
        .map(|g| if all { g } else { readable(g, a, acc) })
        .collect()
}

/// The grant `g` as `acc`, who does not manage roles, sees it: only the presets of fields that `acc` may read, because a preset may fill
/// in a field that is hidden from the people who hold the grant.
fn readable(mut g: Grant, a: &Access, acc: &Caller) -> Grant {
    let Some(mut presets) = g.presets.take() else {
        return g;
    };
    let read = a.can(acc, &g.collection, privileges::SELECT);
    let seen = a.collection(&g.collection).filter(|_| read);
    let seen = seen.map(|c| visible(a, c, acc, privileges::SELECT));
    presets.retain(|field, _| seen.as_ref().is_some_and(|c| c.field(field).is_some()));
    g.presets = Some(presets).filter(|p| !p.is_empty());
    g
}
