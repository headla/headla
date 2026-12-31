//! The user repository: accounts and their role memberships.

use super::basis::Basis;
use super::person_change::PersonChange;
use super::raise::{Raise, Saved};
use super::role_change::{hold_as_checked, Checked, RoleChange, HELD};
use super::save;
use crate::repositories::access::administrators;
use crate::repositories::shared::rows::{json_all, json_one, json_query};
use crate::{commit, db_err, log_only, Db};
use async_trait::async_trait;
use headla_core::items::told;
use headla_core::users::personal::{Personal, PersonalChange};
use headla_core::users::theme::{Preferences, ThemeChange};
use headla_core::*;
use sqlx::Postgres;

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn by_email(&self, email: &str) -> ApiResult<Option<User>>;
    async fn list(&self) -> ApiResult<Vec<User>>;
    async fn get(&self, id: &str) -> ApiResult<Option<User>>;
    /// Role ids the user holds (sorted).
    async fn roles(&self, id: &str) -> ApiResult<Vec<String>>;
    async fn insert(&self, u: &User, roles: &[String], audit: Audit) -> ApiResult<()>;
    /// Save the fields of `change`, and no other field (issue #1156); `roles` names the roles the change was checked against and the new ones, if any, and `raise` says what happens to their token version, in the same
    /// transaction (no other write touches the version). Refused (409) when it leaves no active administrator, and when the
    /// person no longer has the roles that `roles` was checked against (issue #1106).
    async fn update(
        &self,
        change: &PersonChange<'_>,
        roles: Option<RoleChange<'_>>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Saved>;
    /// Save the fields of `change`, a new password among them, only while the stored person is as `basis` says (issue #1294). None
    /// when they are not, or are gone: nothing is written then, and `audit` with all it carries is dropped.
    async fn update_if(
        &self,
        change: &PersonChange<'_>,
        basis: Basis<'_>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Option<Saved>>;
    /// Store `new`, another hash of the same password, in place of the hash `checked` (issue #1506). False when another hash is stored by
    /// now: nothing is written then. It is no new password: no session, link, lock or count changes, and there is no activity entry.
    async fn renew_password_hash(&self, id: &str, checked: &str, new: &str) -> ApiResult<bool>;
    /// Remove the user; refused (409) when it leaves no active administrator, and when the roles are not as `checked`.
    async fn delete(&self, id: &str, checked: &Checked, audit: Audit) -> ApiResult<()>;
    /// Stamp `last_access`, forget the failed sign-ins and log the sign-in.
    async fn record_login(&self, id: &str, audit: Audit) -> ApiResult<()>;
    /// Count one failed sign-in of an account (the account lock). The account locks until `until` (Unix seconds)
    /// when this failure is the `failures`-th one; a locked account is not counted again. Answers whether this
    /// failure locked it. `now` is the time of the check (Unix seconds).
    async fn fail_sign_in(&self, id: &str, failures: u32, until: i64, now: i64) -> ApiResult<bool>;
    /// Lift the lock of an account and forget its failed sign-ins; `audit` is the entry of a lift (None: no lock was
    /// in force, so only the count goes). Refused (409) when the roles are not as `checked`.
    async fn unlock(&self, id: &str, checked: &Checked, audit: Option<Audit>) -> ApiResult<()>;
    /// Write an activity entry on its own (a failed sign-in, a requested reset): nothing else changes.
    async fn log_event(&self, audit: Audit) -> ApiResult<()>;
    /// Write the entry of an invite sent again to the user `id`, with the link and the message it carries; refused (409) when the
    /// roles are not as `checked` and when the user is no longer invited (issue #1409).
    async fn send_invite_again(&self, id: &str, checked: &Checked, audit: Audit) -> ApiResult<()>;
    /// The theme preferences of a user (a person who never chose follows the system).
    async fn preferences(&self, id: &str) -> ApiResult<Preferences>;
    /// Save what `c` names of the theme preferences of a user, column by column, and log the change.
    async fn set_preferences(&self, id: &str, c: &ThemeChange, audit: Audit) -> ApiResult<()>;
    /// The language and the time zone a user chose for the admin (each none until chosen).
    async fn personal(&self, id: &str) -> ApiResult<Personal>;
    /// Save the language and the time zone of a user and log the change.
    /// Save what `c` names, column by column; the answer is both choices as stored.
    async fn set_personal(&self, id: &str, c: &PersonalChange, audit: Audit)
        -> ApiResult<Personal>;
    /// The size of the text and the font a user chose (a person who never chose reads the default of both).
    async fn reading(&self, id: &str) -> ApiResult<headla_core::users::reading::Reading>;
    /// Save the size of the text and the font of a user (a word left out, `None`, keeps what is stored, so two requests that name one
    /// each never undo each other), log the change, and answer what is stored.
    async fn set_reading(
        &self,
        id: &str,
        text_size: Option<&str>,
        font: Option<&str>,
        audit: Audit,
    ) -> ApiResult<headla_core::users::reading::Reading>;
}

#[derive(Debug)]
pub struct PgUserRepository {
    pub db: Db,
}

/// A duplicate email becomes a friendly message.
pub(super) fn email_taken(email: &str) -> impl FnOnce(sqlx::Error) -> ApiError + '_ {
    move |e| match db_err(e, true) {
        ApiError::NotUnique(_) => {
            ApiError::not_unique(format!("A user with email {} already exists.", told(email)))
        }
        other => other,
    }
}

impl PgUserRepository {
    async fn one(&self, sql: &'static str, key: &str) -> ApiResult<Option<User>> {
        json_one(&self.db, json_query(sql.to_string()).bind(key)).await
    }
}

/// A query that reads users as JSON, ending in `$rest` (a `WHERE` or an `ORDER BY`): the row, the end of a lock in Unix seconds, and
/// the time zone the person chose (issue #109), which their profile shows.
macro_rules! user_sql {
    ($rest:literal) => {
        concat!(
            "SELECT to_jsonb(u) || jsonb_build_object('locked_until', COALESCE(EXTRACT(EPOCH FROM u.locked_until)::bigint, 0), ",
            "'time_zone', (SELECT p.time_zone FROM headla_user_preferences p WHERE p.user_id = u.id)) FROM headla_users u ",
            $rest
        )
    };
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn by_email(&self, email: &str) -> ApiResult<Option<User>> {
        self.one(user_sql!("WHERE lower(u.email) = lower($1)"), email.trim())
            .await
    }

    async fn list(&self) -> ApiResult<Vec<User>> {
        let sql = user_sql!("ORDER BY u.email");
        json_all(&self.db, json_query(sql.to_string())).await
    }

    async fn get(&self, id: &str) -> ApiResult<Option<User>> {
        self.one(user_sql!("WHERE u.id = $1"), id).await
    }

    async fn roles(&self, id: &str) -> ApiResult<Vec<String>> {
        sqlx::query_scalar::<Postgres, String>(HELD)
            .bind(id)
            .fetch_all(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))
    }

    async fn insert(&self, u: &User, roles: &[String], audit: Audit) -> ApiResult<()> {
        save::insert(&self.db, u, roles, audit).await
    }

    async fn update(
        &self,
        change: &PersonChange<'_>,
        roles: Option<RoleChange<'_>>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Saved> {
        let saved = save::save(&self.db, (change, None), roles, raise, audit).await?;
        saved.ok_or_else(ApiError::forbidden)
    }

    async fn update_if(
        &self,
        change: &PersonChange<'_>,
        basis: Basis<'_>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Option<Saved>> {
        save::save(&self.db, (change, Some(basis)), None, raise, audit).await
    }

    async fn renew_password_hash(&self, id: &str, checked: &str, new: &str) -> ApiResult<bool> {
        let sql = "UPDATE headla_users SET password_hash = $3 WHERE id = $1 AND password_hash = $2";
        let renewed = sqlx::query(sql).bind(id).bind(checked).bind(new);
        let renewed = renewed.execute(&self.db.pool).await;
        Ok(renewed.map_err(|e| db_err(e, true))?.rows_affected() > 0)
    }

    async fn delete(&self, id: &str, checked: &Checked, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        let before = administrators::hold(&mut tx).await?;
        hold_as_checked(&mut tx, id, checked).await?;
        sqlx::query("DELETE FROM headla_users WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        administrators::still_one(&mut tx, before).await?;
        commit(tx, &audit).await
    }

    async fn record_login(&self, id: &str, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query(
            "UPDATE headla_users SET last_access = now(), failed_sign_ins = 0 WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        commit(tx, &audit).await
    }

    async fn fail_sign_in(&self, id: &str, failures: u32, until: i64, now: i64) -> ApiResult<bool> {
        let locked = sqlx::query_scalar::<Postgres, bool>(
            "UPDATE headla_users SET
                failed_sign_ins = CASE WHEN failed_sign_ins + 1 >= $2 THEN 0 ELSE failed_sign_ins + 1 END,
                locked_until = CASE WHEN failed_sign_ins + 1 >= $2 THEN to_timestamp(CAST($3 AS double precision)) ELSE locked_until END
             WHERE id = $1 AND (locked_until IS NULL OR locked_until <= to_timestamp(CAST($4 AS double precision)))
             RETURNING failed_sign_ins = 0",
        )
        .bind(id)
        .bind(i32::try_from(failures).unwrap_or(i32::MAX))
        .bind(until)
        .bind(now)
        .fetch_optional(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
        Ok(locked == Some(true))
    }

    async fn unlock(&self, id: &str, checked: &Checked, audit: Option<Audit>) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        hold_as_checked(&mut tx, id, checked).await?;
        sqlx::query(
            "UPDATE headla_users SET failed_sign_ins = 0, locked_until = NULL WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        crate::commit_all(tx, audit.as_slice()).await
    }

    async fn log_event(&self, audit: Audit) -> ApiResult<()> {
        log_only(self.db.begin().await?, &audit).await
    }

    async fn send_invite_again(&self, id: &str, checked: &Checked, audit: Audit) -> ApiResult<()> {
        super::invite::send_again(&self.db, id, checked, &audit).await
    }

    async fn preferences(&self, id: &str) -> ApiResult<Preferences> {
        super::preferences::get(&self.db, id).await
    }

    async fn set_preferences(&self, id: &str, c: &ThemeChange, audit: Audit) -> ApiResult<()> {
        super::preferences::set(&self.db, id, c, audit).await
    }

    async fn personal(&self, id: &str) -> ApiResult<Personal> {
        super::preferences::personal(&self.db, id).await
    }

    async fn set_personal(
        &self,
        id: &str,
        c: &PersonalChange,
        audit: Audit,
    ) -> ApiResult<Personal> {
        super::preferences::set_personal(&self.db, id, c, audit).await
    }
    async fn reading(&self, id: &str) -> ApiResult<headla_core::users::reading::Reading> {
        super::preferences::reading(&self.db, id).await
    }
    async fn set_reading(
        &self,
        id: &str,
        text_size: Option<&str>,
        font: Option<&str>,
        audit: Audit,
    ) -> ApiResult<headla_core::users::reading::Reading> {
        super::preferences::set_reading(&self.db, id, text_size, font, audit).await
    }
}
