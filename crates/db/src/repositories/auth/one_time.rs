//! The one-time token repository: links sent by email (an invite, a password
//! reset, the confirmation of a new email address). Only the SHA-256 digest of a secret is stored. A link works once and
//! before it expires; a new one for the same person and purpose replaces the old.

use crate::repositories::users::role_change::hold;
use crate::{db_err, Db, Tx};
use async_trait::async_trait;
use headla_core::*;

/// What a link was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Invite,
    Reset,
    /// Confirms the new address of an email change; the address is the payload.
    EmailChange,
    /// The person signed in with a provider again: for a few minutes they may link, unlink or add a password.
    Fresh,
    /// A provider sign-in that waits for the code of the second factor; the payload says how it went.
    Pending,
}

impl Purpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Purpose::Invite => "invite",
            Purpose::Reset => "reset",
            Purpose::EmailChange => "email_change",
            Purpose::Fresh => "fresh",
            Purpose::Pending => "pending",
        }
    }

    pub fn parse(text: &str) -> Option<Purpose> {
        match text {
            "invite" => Some(Purpose::Invite),
            "reset" => Some(Purpose::Reset),
            "email_change" => Some(Purpose::EmailChange),
            "fresh" => Some(Purpose::Fresh),
            "pending" => Some(Purpose::Pending),
            _ => None,
        }
    }
}

/// A link that was used up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consumed {
    pub user_id: String,
    pub purpose: Purpose,
    /// What the link applies (the new address of an email change), or the address it went to (an invite, a reset).
    pub payload: String,
}

#[async_trait]
pub trait OneTimeRepository: Send + Sync {
    /// Store a link's digest for `user_id`, valid for `ttl_secs`, with what it applies
    /// (`payload`); earlier unused links of the same person and purpose stop working.
    async fn issue_with(
        &self,
        (token_hash, user_id, purpose): (&str, &str, Purpose),
        ttl_secs: u64,
        payload: &str,
    ) -> ApiResult<()>;
    /// Use a link up when it exists, is unused and has not expired; None otherwise. Two
    /// requests with one link never both succeed.
    async fn consume_full(&self, token_hash: &str) -> ApiResult<Option<Consumed>>;
    /// Look at a link without using it up (so the rules of a new password can be checked for
    /// the right person first): the same answer as `consume_full`, nothing changes.
    async fn peek(&self, token_hash: &str) -> ApiResult<Option<Consumed>>;

    /// [`issue_with`](Self::issue_with) for a link that applies nothing.
    async fn issue(
        &self,
        token_hash: &str,
        user_id: &str,
        purpose: Purpose,
        ttl_secs: u64,
    ) -> ApiResult<()> {
        self.issue_with((token_hash, user_id, purpose), ttl_secs, "")
            .await
    }

    /// [`consume_full`](Self::consume_full) without the payload: (person, purpose).
    async fn consume(&self, token_hash: &str) -> ApiResult<Option<(String, Purpose)>> {
        Ok(self
            .consume_full(token_hash)
            .await?
            .map(|c| (c.user_id, c.purpose)))
    }
}

/// Store a link's digest, and stop the earlier unused links of the same person and purpose, in the
/// transaction `tx` (alone, or together with the change the link belongs to). The person's row is locked first, as a save of the person
/// does: a save at the same moment waits for the link and then sees it, so a new password or address ends it too (issue #1390).
pub(crate) async fn store_link(tx: &mut Tx, link: &NewLink) -> ApiResult<()> {
    hold(tx, &link.user_id).await?;
    sqlx::query(
        "UPDATE headla_one_time_tokens SET used = now()
         WHERE user_id = $1 AND purpose = $2 AND used IS NULL",
    )
    .bind(&link.user_id)
    .bind(&link.purpose)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    sqlx::query(
        "INSERT INTO headla_one_time_tokens (token_hash, user_id, purpose, payload, expires)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
    )
    .bind(&link.token_hash)
    .bind(&link.user_id)
    .bind(&link.purpose)
    .bind(&link.payload)
    .bind(link.ttl_secs as f64)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

/// Stop the open links with which the person `user_id` could set a password (reset and invite), in the transaction `tx` of the save that
/// gives them a new password or a new address (issue #1294). Tickets of other kinds stay.
pub(crate) async fn end_password_links(tx: &mut Tx, user_id: &str) -> ApiResult<()> {
    sqlx::query(
        "UPDATE headla_one_time_tokens SET used = now()
         WHERE user_id = $1 AND purpose IN ('invite', 'reset') AND used IS NULL",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

#[derive(Debug)]
pub struct PgOneTimeRepository {
    pub db: Db,
}

#[async_trait]
impl OneTimeRepository for PgOneTimeRepository {
    async fn issue_with(
        &self,
        (token_hash, user_id, purpose): (&str, &str, Purpose),
        ttl_secs: u64,
        payload: &str,
    ) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        let link = NewLink {
            token_hash: token_hash.into(),
            user_id: user_id.into(),
            purpose: purpose.as_str().into(),
            ttl_secs,
            payload: payload.into(),
        };
        store_link(&mut tx, &link).await?;
        tx.commit().await.map_err(|e| db_err(e, true))
    }

    async fn peek(&self, token_hash: &str) -> ApiResult<Option<Consumed>> {
        self.take(
            "SELECT user_id, purpose, payload FROM headla_one_time_tokens
             WHERE token_hash = $1 AND used IS NULL AND expires > now()",
            token_hash,
        )
        .await
    }

    async fn consume_full(&self, token_hash: &str) -> ApiResult<Option<Consumed>> {
        self.take(
            "UPDATE headla_one_time_tokens SET used = now()
             WHERE token_hash = $1 AND used IS NULL AND expires > now()
             RETURNING user_id, purpose, payload",
            token_hash,
        )
        .await
    }
}

impl PgOneTimeRepository {
    /// Run a statement that answers (user, purpose, payload) for one digest.
    async fn take(&self, sql: &'static str, token_hash: &str) -> ApiResult<Option<Consumed>> {
        let row: Option<(String, String, String)> = sqlx::query_as(sql)
            .bind(token_hash)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, true))?;
        Ok(row.and_then(|(user_id, purpose, payload)| {
            Some(Consumed {
                user_id,
                purpose: Purpose::parse(&purpose)?,
                payload,
            })
        }))
    }
}
