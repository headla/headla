//! The settings repository: the one `headla_settings` row (every project setting,
//! plus the project's own state: the seeded flag and the id of the project).

mod row;
mod seed;

use crate::repositories::shared::rows::RunIn;
use crate::{commit, db_err, Db, Tx};
use async_trait::async_trait;
use headla_core::*;
use sqlx::Postgres;

/// What a save makes of the settings that are stored: the settings to store and the entry of the activity log, None when there is nothing
/// to save, or why it is refused.
pub type SettingsChange<'a> =
    &'a (dyn Fn(&Settings) -> ApiResult<Option<(Settings, Audit)>> + Sync);

#[async_trait]
pub trait SettingsRepository: Send + Sync {
    /// Every setting, as they are stored at one moment: a save beside the read shows in all of them or in none (issue #1935).
    async fn get(&self) -> ApiResult<Settings>;
    /// Store what `change` makes of the settings, with its activity entry. `change` gets them as they are stored, and no other save writes
    /// them until this one is done, so two saves at once keep the settings of both (issue #1889). The answer is the settings as they are
    /// stored now, and whether something was written.
    async fn update(&self, change: SettingsChange<'_>) -> ApiResult<(Settings, bool)>;
    /// Store the demo grants and row policies, order the collections, start the
    /// log fresh with `log` (in its order) and mark the project as seeded, in one transaction.
    async fn finish_seed(
        &self,
        grants: &[Grant],
        policies: &[RowPolicy],
        order: &[&str],
        log: &[Audit],
    ) -> ApiResult<()>;
    /// Whether PostgreSQL answers.
    async fn ping(&self) -> bool;
    /// Was the project made by `--demo` (it holds demo content and demo logins)?
    async fn is_demo(&self) -> bool;
    /// The id of the project, which the marker beside its files names (issue #1863).
    async fn project_id(&self) -> ApiResult<String>;
    /// Give the project the id `id` (a UUID), with its activity entry.
    async fn set_project_id(&self, id: &str, audit: Audit) -> ApiResult<()>;
    /// The offset east of UTC, in minutes, that the time zone `zone` had at `secs` seconds since 1970, read from the database's
    /// zone rules (summer time included), so an email can say a moment in the project's zone (issue #109). None when not known.
    async fn offset_at(&self, _secs: i64, _zone: &str) -> ApiResult<Option<i32>> {
        Ok(None)
    }
}

#[derive(Debug)]
pub struct PgSettingsRepository {
    pub db: Db,
}

/// Write every setting of the row.
async fn write(tx: &mut Tx, s: &Settings) -> ApiResult<()> {
    sqlx::query(
        "UPDATE headla_settings SET smtp_host = $1, smtp_port = $2, smtp_security = $3,
                smtp_username = $4, smtp_password_enc = $5, mail_from = $6
         WHERE id = 1",
    )
    .bind(&s.mail.host)
    .bind(i32::from(s.mail.port))
    .bind(&s.mail.security)
    .bind(&s.mail.username)
    .bind(&s.mail.password_enc)
    .bind(&s.mail.from)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    sqlx::query(
        "UPDATE headla_settings SET project_name = $1, default_language = $2,
                signin_image_url = $3, signin_image_side = $4, password_min_length = $5,
                check_breached_passwords = $6, session_idle_hours = $7,
                session_absolute_days = $8, session_unremembered_hours = $9,
                account_lock_failures = $10, account_lock_minutes = $11, default_time_zone = $12,
                two_factor_offer_closed = $13, keep_camera_data = $14
         WHERE id = 1",
    )
    .bind(&s.project_name)
    .bind(&s.default_language)
    .bind(&s.signin_image_url)
    .bind(&s.signin_image_side)
    .bind(i32::try_from(s.password_min_length).unwrap_or(15))
    .bind(s.check_breached_passwords)
    .bind(i32::try_from(s.session.idle_hours).unwrap_or(24))
    .bind(i32::try_from(s.session.absolute_days).unwrap_or(30))
    .bind(i32::try_from(s.session.unremembered_hours).unwrap_or(12))
    .bind(i32::try_from(s.lock.failures).unwrap_or(10))
    .bind(i32::try_from(s.lock.minutes).unwrap_or(15))
    .bind(&s.default_time_zone)
    .bind(s.two_factor_offer_closed)
    .bind(s.keep_camera_data)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    Ok(())
}

#[async_trait]
impl SettingsRepository for PgSettingsRepository {
    async fn offset_at(&self, secs: i64, zone: &str) -> ApiResult<Option<i32>> {
        // The wall clock in the zone less the wall clock in UTC, at one instant; a zone PostgreSQL does not know is an error.
        sqlx::query_scalar(
            "SELECT CAST(EXTRACT(EPOCH FROM (to_timestamp(CAST($1 AS double precision)) AT TIME ZONE $2)
                    - (to_timestamp(CAST($1 AS double precision)) AT TIME ZONE 'UTC')) / 60 AS integer)",
        )
        .bind(secs)
        .bind(zone)
        .fetch_one(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))
    }

    async fn get(&self) -> ApiResult<Settings> {
        let mut conn = self.db.connection().await?;
        row::read(&mut conn).await
    }

    async fn update(&self, change: SettingsChange<'_>) -> ApiResult<(Settings, bool)> {
        let mut tx = self.db.begin().await?;
        // Locked first and read after it: the read then sees what the save before this one stored.
        sqlx::query("SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE")
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        let current = row::read(&mut tx).await?;
        let Some((new, audit)) = change(&current)? else {
            return Ok((current, false));
        };
        write(&mut tx, &new).await?;
        commit(tx, &audit).await?;
        Ok((new, true))
    }

    async fn finish_seed(
        &self,
        grants: &[Grant],
        policies: &[RowPolicy],
        order: &[&str],
        log: &[Audit],
    ) -> ApiResult<()> {
        let mut tx = self.db.begin_in_turn().await?;
        seed::access(&mut tx, grants, policies).await?;
        seed::project(&mut tx, order).await?;
        crate::commit_all(tx, log).await
    }

    async fn ping(&self) -> bool {
        sqlx::query_scalar::<Postgres, i32>("SELECT 1")
            .fetch_one(&self.db.pool)
            .await
            .is_ok()
    }

    async fn project_id(&self) -> ApiResult<String> {
        sqlx::query_scalar("SELECT project_id::text FROM headla_settings WHERE id = 1")
            .fetch_one(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))
    }

    async fn set_project_id(&self, id: &str, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query("UPDATE headla_settings SET project_id = $1::uuid WHERE id = 1")
            .bind(id)
            .run_in(&mut tx)
            .await?;
        commit(tx, &audit).await
    }

    async fn is_demo(&self) -> bool {
        sqlx::query_scalar::<Postgres, bool>("SELECT demo FROM headla_settings WHERE id = 1")
            .fetch_one(&self.db.pool)
            .await
            .unwrap_or(false)
    }
}
