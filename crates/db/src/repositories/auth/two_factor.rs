//! The two-factor repository: the TOTP secret of a person, the newest code step used
//! (a code works once) and their recovery codes (salted digests, each good once).

use crate::repositories::users::raise;
use crate::repositories::users::role_change::{hold_as_checked, Checked};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// A stored recovery code: only its Argon2id hash (the PHC string holds the salt).
#[derive(Clone, PartialEq)]
pub struct RecoveryCode {
    pub id: i64,
    pub code_hash: String,
}

impl std::fmt::Debug for RecoveryCode {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecoveryCode")
            .field("id", &self.id)
            .field("code_hash", &"[redacted]")
            .finish()
    }
}

#[async_trait]
pub trait TwoFactorRepository: Send + Sync {
    /// Keep a new, not yet confirmed secret; false when two-factor is already on.
    async fn begin(&self, user_id: &str, secret_enc: &str) -> ApiResult<bool>;
    /// Turn two-factor on (the code of `step` was just used) with these recovery code
    /// hashes; the old codes are replaced. The person's token version is raised in the same transaction, so every session of
    /// theirs ends (#781); the raised version, to which the person's own session is renewed.
    async fn enable(&self, user_id: &str, step: i64, hashes: &[String]) -> ApiResult<i64>;
    /// Turn two-factor off: the secret and every recovery code go, and the token version is raised with it as
    /// [`Self::enable`] does (#781); the raised version. Not-found when the person is not there (#889).
    async fn disable(&self, user_id: &str) -> ApiResult<i64>;
    /// An administrator's reset for a lost device: two-factor off as [`Self::disable`] does, with the person's token version
    /// raised in the same transaction, so every session of theirs ends even when removing its rows fails (#747). Not-found when
    /// the person is not there (#889); the service loads the person first and refuses an unknown one before this. Refused (409)
    /// when the person's roles are not as `checked` (#1122).
    async fn reset(&self, user_id: &str, checked: &Checked) -> ApiResult<()>;
    /// Take `step` for this person; false when it (or a newer one) was already used.
    async fn use_step(&self, user_id: &str, step: i64) -> ApiResult<bool>;
    /// Replace the recovery codes.
    async fn replace_codes(&self, user_id: &str, hashes: &[String]) -> ApiResult<()>;
    /// The recovery codes not used yet.
    async fn unused_codes(&self, user_id: &str) -> ApiResult<Vec<RecoveryCode>>;
    /// Use a recovery code up; false when it was already used.
    async fn use_code(&self, id: i64) -> ApiResult<bool>;
}

#[derive(Debug)]
pub struct PgTwoFactorRepository {
    pub db: Db,
}

async fn put_codes(tx: &mut crate::Tx, user_id: &str, hashes: &[String]) -> ApiResult<()> {
    sqlx::query("DELETE FROM headla_recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    for hash in hashes {
        sqlx::query("INSERT INTO headla_recovery_codes (user_id, code_hash) VALUES ($1, $2)")
            .bind(user_id)
            .bind(hash)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_err(e, true))?;
    }
    Ok(())
}

/// Two-factor on: the code of the step in `$2` was just used.
const FACTOR_ON: &str =
    "UPDATE headla_users SET totp_enabled = true, totp_last_step = $2 WHERE id = $1";

/// Two-factor off, by the person themselves or by an administrator's reset (a lost device).
const OFF: &str =
    "UPDATE headla_users SET totp_enabled = false, totp_secret_enc = NULL, totp_last_step = 0
     WHERE id = $1";

/// The version a raise of one person gave them; not-found when the person is not there any more (a missing row is not a
/// refused permission: the services check permissions before they call the repository, #889).
fn version_of(raised: &[raise::Raised]) -> ApiResult<i64> {
    raised
        .first()
        .map(|r| r.version)
        .ok_or_else(|| ApiError::not_found("There is no such user."))
}

/// Turn two-factor off, remove every recovery code and raise the token version, in one transaction; the raised version. Refused when
/// the person's roles are not as `checked`.
async fn turn_off(db: &Db, user_id: &str, checked: &Checked) -> ApiResult<i64> {
    let mut tx = db.begin().await?;
    hold_as_checked(&mut tx, user_id, checked).await?;
    sqlx::query(OFF)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    put_codes(&mut tx, user_id, &[]).await?;
    let version = version_of(&raise::raise(&mut tx, &[user_id.to_string()]).await?)?;
    tx.commit().await.map_err(|e| db_err(e, true))?;
    Ok(version)
}

#[async_trait]
impl TwoFactorRepository for PgTwoFactorRepository {
    async fn begin(&self, user_id: &str, secret_enc: &str) -> ApiResult<bool> {
        sqlx::query(
            "UPDATE headla_users SET totp_secret_enc = $2, totp_last_step = 0
             WHERE id = $1 AND NOT totp_enabled",
        )
        .bind(user_id)
        .bind(secret_enc)
        .execute(&self.db.pool)
        .await
        .map(|d| d.rows_affected() > 0)
        .map_err(|e| db_err(e, true))
    }

    async fn enable(&self, user_id: &str, step: i64, hashes: &[String]) -> ApiResult<i64> {
        let mut tx = self.db.begin().await?;
        sqlx::query(FACTOR_ON)
            .bind(user_id)
            .bind(step)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        put_codes(&mut tx, user_id, hashes).await?;
        let version = version_of(&raise::raise(&mut tx, &[user_id.to_string()]).await?)?;
        tx.commit().await.map_err(|e| db_err(e, true))?;
        Ok(version)
    }

    async fn disable(&self, user_id: &str) -> ApiResult<i64> {
        turn_off(&self.db, user_id, &Checked::AnyRoles).await
    }

    async fn reset(&self, user_id: &str, checked: &Checked) -> ApiResult<()> {
        turn_off(&self.db, user_id, checked).await.map(|_| ())
    }

    async fn use_step(&self, user_id: &str, step: i64) -> ApiResult<bool> {
        sqlx::query(
            "UPDATE headla_users SET totp_last_step = $2 WHERE id = $1 AND totp_last_step < $2",
        )
        .bind(user_id)
        .bind(step)
        .execute(&self.db.pool)
        .await
        .map(|d| d.rows_affected() > 0)
        .map_err(|e| db_err(e, true))
    }

    async fn replace_codes(&self, user_id: &str, hashes: &[String]) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        put_codes(&mut tx, user_id, hashes).await?;
        tx.commit().await.map_err(|e| db_err(e, true))
    }

    async fn unused_codes(&self, user_id: &str) -> ApiResult<Vec<RecoveryCode>> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT id, code_hash FROM headla_recovery_codes
             WHERE user_id = $1 AND used IS NULL ORDER BY id",
        )
        .bind(user_id)
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
        Ok(rows
            .into_iter()
            .map(|(id, code_hash)| RecoveryCode { id, code_hash })
            .collect())
    }

    async fn use_code(&self, id: i64) -> ApiResult<bool> {
        sqlx::query("UPDATE headla_recovery_codes SET used = now() WHERE id = $1 AND used IS NULL")
            .bind(id)
            .execute(&self.db.pool)
            .await
            .map(|d| d.rows_affected() > 0)
            .map_err(|e| db_err(e, true))
    }
}
