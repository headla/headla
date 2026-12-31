//! The account lock of a person, lifted (issue #283). The lock itself is made by the sign-in (`auth/lock.rs`). An
//! administrator lifts it here, and a new password lifts it too (the repository clears the lock whenever the password
//! changes); every lift that really ends a lock is written to the activity list (review of issue #412). The save of a
//! changed person also points a refusal of the last administrator at the field that caused it (issue #508).

use super::{check_account, UserService};
use crate::shared::crud::CrudService;
use crate::shared::saved::save_permissions;
use headla_core::auth::account_lock::lock_left;
use headla_core::*;
use headla_db::{Checked, PersonChange, Raise, RoleChange, Saved, UserRepository};

impl UserService {
    /// Lift the account lock of a user (issue #283): an administrator with `headla:users` update, without a column list, may do it. The count of
    /// failed sign-ins always starts again; the lift is written to the activity list only when a lock was in force.
    pub async fn unlock(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.access().await?;
        a.require_whole(acc, "headla:users", "update")?;
        let user = self
            .users
            .get(id)
            .await?
            .ok_or_else(|| ApiError::not_found("There is no such user."))?;
        let checked = check_account(&a, acc, (id, &self.users.roles(id).await?))?;
        let audit = (lock_left(user.locked_until, (self.ctx.clock)()) > 0).then(|| {
            let mut audit = Audit::new(acc, "account_unlocked", "users", id);
            audit.user = Some(id.to_string());
            audit.after = Some(serde_json::json!({ "reason": "administrator" }));
            audit
        });
        self.users.unlock(id, &checked, audit).await?;
        self.written().await;
        Ok(())
    }

    /// Save a changed user (`old` as it was read) with what `raise` does to their token version: a new password that ends a
    /// lock writes the lift too. `before` are the roles the person had and `roles` the new ones, if any; new roles are saved only
    /// against `before`, and any other change as `checked` says. New roles and a new status change who may do what (issue #1872); after any
    /// other change the cache is cleared, and no instance has to build its permissions again.
    pub(super) async fn save(
        &self,
        (old, new): (&User, &User),
        ((before, roles), checked): ((&[String], Option<&[String]>), Checked),
        raise: Raise<'static>,
        audit: Audit,
        acc: &Caller,
    ) -> ApiResult<Saved> {
        let permissions = roles.is_some() || new.status != old.status;
        let (users, now, acc) = (self.users.clone(), (self.ctx.clock)(), acc.clone());
        let (old, new) = (old.clone(), new.clone());
        let (before, roles) = (before.to_vec(), roles.map(<[String]>::to_vec));
        let save = async move {
            let compare = roles.is_some() || checked != Checked::AnyRoles;
            let change = compare.then_some(RoleChange {
                checked: &before,
                new: roles.as_deref(),
            });
            let saved = users
                .update(&between(&old, &new), change, raise, audit)
                .await
                .map_err(|e| pointed(e, &old, &new, roles.is_some()))?;
            if new.password_hash != old.password_hash {
                record_password_lift(&*users, (&old, now), &acc, "password_set").await;
            }
            Ok(saved)
        };
        if permissions {
            return save_permissions(&self.ctx, save).await;
        }
        let saved = save.await?;
        self.written().await;
        Ok(saved)
    }
}

/// The fields that differ between a person as they were read (`old`) and as the request wants them (`new`): a value the request repeats is
/// not written, so it never undoes the change of another request (issue #1156). An address that changes is no longer verified until the
/// person confirms it (a provider links an account by a verified address only); the repository sees to that.
fn between<'a>(old: &User, new: &'a User) -> PersonChange<'a> {
    let changed = |was: &str, is: &'a str| (was != is).then_some(is);
    PersonChange {
        email: changed(&old.email, &new.email),
        first_name: changed(&old.first_name, &new.first_name),
        last_name: changed(&old.last_name, &new.last_name),
        password_hash: changed(&old.password_hash, &new.password_hash),
        status: changed(&old.status, &new.status),
        ..PersonChange::of(&new.id)
    }
}

/// The refusal of the last administrator, pointed at the field of the change that took them away: `status` when they
/// stop being active, else `roles` when their roles change. Any other error, or another change, is returned as it is.
fn pointed(e: ApiError, old: &User, new: &User, roles_change: bool) -> ApiError {
    if e != last_administrator() {
        return e;
    }
    if old.status == "active" && new.status != "active" {
        last_administrator_at("status")
    } else if roles_change {
        last_administrator_at("roles")
    } else {
        e
    }
}

/// Write `account_unlocked` when a new password ended the lock of `user`. `user` is the account as it was read before
/// the change (the repository clears the lock with the new password); `reason` says which change it was. Best effort:
/// the password is saved already, so a failure here is logged and not answered.
pub(crate) async fn record_password_lift(
    users: &dyn UserRepository,
    (user, now): (&User, u64),
    who: &Caller,
    reason: &str,
) {
    if lock_left(user.locked_until, now) == 0 {
        return;
    }
    let mut audit = Audit::new(who, "account_unlocked", "users", &user.id);
    audit.user = Some(user.id.clone());
    audit.after = Some(serde_json::json!({ "reason": reason }));
    if let Err(e) = users.log_event(audit).await {
        tracing::error!(error = %e, "could not record the unlock of an account");
    }
}
