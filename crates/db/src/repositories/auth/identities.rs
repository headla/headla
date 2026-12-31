//! The identity repository: the providers a person is known to (issue #127). One subject of one provider belongs to one account;
//! linking and unlinking are written with an activity entry in the same transaction (a security event), and an account
//! is never left without a way to sign in: the last one is not removed (the check is made in the same transaction).

use crate::{commit, db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// A person as one provider knows them, linked to an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub id: i64,
    pub user_id: String,
    pub provider: String,
    pub subject: String,
    /// What the provider said the address was when it was linked: a note, never a key.
    pub email: String,
    pub created: String,
}

#[async_trait]
pub trait IdentityRepository: Send + Sync {
    /// The account a provider's subject is linked to.
    async fn owner(&self, provider: &str, subject: &str) -> ApiResult<Option<String>>;
    /// The providers an account is linked to, oldest first.
    async fn of_user(&self, user_id: &str) -> ApiResult<Vec<Identity>>;
    /// Link `subject` of `provider` to the account; the entry of `audit` is written with it. A subject that belongs to
    /// another account is refused (`NotUnique`).
    async fn add(
        &self,
        (user_id, provider, subject): (&str, &str, &str),
        email: &str,
        audit: Audit,
    ) -> ApiResult<()>;
    /// Note that the person signed in with it just now.
    async fn used(&self, provider: &str, subject: &str) -> ApiResult<()>;
    /// Unlink one; false when it was not there or it is the account's last way to sign in (no password and no other
    /// provider). The entry of `audit` is written with it.
    async fn remove(&self, user_id: &str, id: i64, audit: Audit) -> ApiResult<bool>;
}

#[derive(Debug)]
pub struct PgIdentityRepository {
    pub db: Db,
}

#[async_trait]
impl IdentityRepository for PgIdentityRepository {
    async fn owner(&self, provider: &str, subject: &str) -> ApiResult<Option<String>> {
        sqlx::query_scalar(
            "SELECT user_id FROM headla_identities WHERE provider = $1 AND subject = $2",
        )
        .bind(provider)
        .bind(subject)
        .fetch_optional(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))
    }

    async fn of_user(&self, user_id: &str) -> ApiResult<Vec<Identity>> {
        let rows: Vec<(i64, String, String, String, String, String)> = sqlx::query_as(
            "SELECT id, user_id, provider, subject, email, to_char(created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             FROM headla_identities WHERE user_id = $1 ORDER BY id",
        )
        .bind(user_id)
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
        Ok(rows
            .into_iter()
            .map(
                |(id, user_id, provider, subject, email, created)| Identity {
                    id,
                    user_id,
                    provider,
                    subject,
                    email,
                    created,
                },
            )
            .collect())
    }

    async fn add(
        &self,
        (user_id, provider, subject): (&str, &str, &str),
        email: &str,
        audit: Audit,
    ) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query("INSERT INTO headla_identities (user_id, provider, subject, email) VALUES ($1, $2, $3, $4)")
            .bind(user_id)
            .bind(provider)
            .bind(subject)
            .bind(email.chars().take(254).collect::<String>())
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        commit(tx, &audit).await
    }

    async fn used(&self, provider: &str, subject: &str) -> ApiResult<()> {
        sqlx::query(
            "UPDATE headla_identities SET last_used = now() WHERE provider = $1 AND subject = $2",
        )
        .bind(provider)
        .bind(subject)
        .execute(&self.db.pool)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
    }

    async fn remove(&self, user_id: &str, id: i64, audit: Audit) -> ApiResult<bool> {
        let mut tx = self.db.begin().await?;
        // Lock the account's row, so two removals at once cannot each see the other way left.
        let hash: Option<String> =
            sqlx::query_scalar("SELECT password_hash FROM headla_users WHERE id = $1 FOR UPDATE")
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| db_err(e, true))?;
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM headla_identities WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| db_err(e, true))?;
        let has_password = hash.is_some_and(|h| !h.is_empty());
        if !headla_core::auth::identity::may_remove(has_password, count as usize) {
            return Ok(false);
        }
        let gone = sqlx::query("DELETE FROM headla_identities WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?
            .rows_affected()
            > 0;
        if gone {
            commit(tx, &audit).await?;
        }
        Ok(gone)
    }
}
