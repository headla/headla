//! Re-sealing everything that is sealed with the server secret, for `headla secret rotate`: the SMTP
//! password, every two-factor secret, the client secret of every sign-in provider, the signing key of every webhook and the variables of messages that wait to be sent (in the
//! outbox and in the queue). All of it happens in **one transaction** with the activity entry, so a
//! rotation either re-seals everything and says so in the activity list, or changes nothing: a
//! value that cannot be opened (its key is not in the keyring) stops it. Sealing itself is not
//! done here (this crate does not know the keys): the caller gives a function per kind of value.
//!
//! Tokens need no migration: an access token carries the id of its key and lives minutes.

use crate::{commit, db_err, Db, Tx};
use headla_core::{ApiError, ApiResult, Audit};
use serde_json::Value;

/// What a sealed value is for; the caller picks the key purpose from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sealed {
    /// The SMTP password in the email settings.
    SmtpPassword,
    /// A person's two-factor secret.
    TwoFactor,
    /// The variables of a message that has not been sent.
    Message,
    /// The client secret of a sign-in provider (Google, GitHub, an OpenID provider).
    ProviderSecret,
    /// The key that signs the deliveries of a webhook.
    WebhookSecret,
}

/// How many values of each kind were sealed again (those already under the current key are left).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resealed {
    pub smtp_password: u64,
    pub two_factor: u64,
    pub provider_secrets: u64,
    pub webhook_secrets: u64,
    pub messages: u64,
}

/// Seal `old` again, or say why it cannot be.
pub type Reseal<'a> = &'a (dyn Fn(Sealed, &str) -> Result<String, String> + Sync);

fn stop(what: &str, why: String) -> ApiError {
    ApiError::internal(format!(
        "rotation stopped, nothing was changed: {what}: {why}"
    ))
}

/// The sealed variables of a message in a JSON payload (`SendMail`), sealed again.
fn reseal_payload(payload: &mut Value, reseal: Reseal<'_>) -> Result<bool, String> {
    let Some(old) = payload
        .get("sealed")
        .and_then(Value::as_str)
        .map(String::from)
    else {
        return Ok(false);
    };
    let new = reseal(Sealed::Message, &old)?;
    if new == old {
        return Ok(false);
    }
    payload["sealed"] = Value::String(new);
    Ok(true)
}

/// The SMTP password; 1 when it was sealed again.
async fn smtp_password(tx: &mut Tx, reseal: Reseal<'_>) -> ApiResult<u64> {
    let smtp: Option<String> =
        sqlx::query_scalar("SELECT smtp_password_enc FROM headla_settings WHERE id = 1 FOR UPDATE")
            .fetch_one(&mut **tx)
            .await
            .map_err(|e| db_err(e, true))?;
    let Some(old) = smtp.filter(|s| !s.is_empty()) else {
        return Ok(0);
    };
    let new = reseal(Sealed::SmtpPassword, &old).map_err(|w| stop("the SMTP password", w))?;
    if new == old {
        return Ok(0);
    }
    sqlx::query("UPDATE headla_settings SET smtp_password_enc = $1 WHERE id = 1")
        .bind(new)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(1)
}

/// A column of sealed text, one value per row: the query that reads and locks the rows (`id`, value), the update that writes
/// one back (`$1` the id, `$2` the value), its kind and how a row is named when it cannot be opened. The SQL is fixed text.
struct SealedColumn {
    kind: Sealed,
    select: &'static str,
    update: &'static str,
    what: &'static str,
}

/// The two-factor secrets.
const TWO_FACTOR: SealedColumn = SealedColumn {
    kind: Sealed::TwoFactor,
    select: "SELECT id, totp_secret_enc FROM headla_users WHERE totp_secret_enc IS NOT NULL ORDER BY id FOR UPDATE",
    update: "UPDATE headla_users SET totp_secret_enc = $2 WHERE id = $1",
    what: "the two-factor secret of user",
};

/// The client secrets of the sign-in providers.
const PROVIDER_SECRETS: SealedColumn = SealedColumn {
    kind: Sealed::ProviderSecret,
    select: "SELECT id, client_secret_enc FROM headla_auth_providers WHERE client_secret_enc IS NOT NULL ORDER BY id FOR UPDATE",
    update: "UPDATE headla_auth_providers SET client_secret_enc = $2 WHERE id = $1",
    what: "the client secret of provider",
};

/// The signing keys of the webhooks.
const WEBHOOK_SECRETS: SealedColumn = SealedColumn {
    kind: Sealed::WebhookSecret,
    select: "SELECT id, secret_enc FROM headla_webhooks ORDER BY id FOR UPDATE",
    update: "UPDATE headla_webhooks SET secret_enc = $2 WHERE id = $1",
    what: "the signing key of webhook",
};

/// The values of one sealed column; how many were sealed again.
async fn sealed_column(tx: &mut Tx, reseal: Reseal<'_>, column: &SealedColumn) -> ApiResult<u64> {
    let rows: Vec<(String, String)> = sqlx::query_as(column.select)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let mut done = 0;
    for (id, old) in rows {
        let new =
            reseal(column.kind, &old).map_err(|w| stop(&format!("{} {id}", column.what), w))?;
        if new != old {
            sqlx::query(column.update)
                .bind(&id)
                .bind(new)
                .execute(&mut **tx)
                .await
                .map_err(|e| db_err(e, true))?;
            done += 1;
        }
    }
    Ok(done)
}

/// The messages that wait in the outbox; how many were sealed again.
async fn outbox_messages(tx: &mut Tx, reseal: Reseal<'_>) -> ApiResult<u64> {
    let waiting: Vec<(String, Value)> = sqlx::query_as(
        "SELECT id, payload FROM headla_outbox WHERE kind = 'job' AND name = 'mail.send' ORDER BY id FOR UPDATE",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    let mut done = 0;
    for (id, mut payload) in waiting {
        let changed = reseal_payload(&mut payload, reseal)
            .map_err(|w| stop(&format!("outbox message {id}"), w))?;
        if changed {
            sqlx::query("UPDATE headla_outbox SET payload = $2 WHERE id = $1")
                .bind(&id)
                .bind(payload)
                .execute(&mut **tx)
                .await
                .map_err(|e| db_err(e, true))?;
            done += 1;
        }
    }
    Ok(done)
}

/// The messages that wait in the queue (not done); how many were sealed again.
async fn queued_messages(tx: &mut Tx, queue: &str, reseal: Reseal<'_>) -> ApiResult<u64> {
    let queued: Vec<(String, Value)> = sqlx::query_as(
        "SELECT id, convert_from(job, 'UTF8')::jsonb FROM apalis.jobs
         WHERE job_type = $1 AND status <> 'Done' ORDER BY id FOR UPDATE",
    )
    .bind(queue)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    let mut done = 0;
    for (id, mut envelope) in queued {
        if envelope["name"] != "mail.send" {
            continue;
        }
        let changed = reseal_payload(&mut envelope["payload"], reseal)
            .map_err(|w| stop(&format!("queued message {id}"), w))?;
        if changed {
            sqlx::query("UPDATE apalis.jobs SET job = convert_to($2, 'UTF8') WHERE id = $1")
                .bind(&id)
                .bind(envelope.to_string())
                .execute(&mut **tx)
                .await
                .map_err(|e| db_err(e, true))?;
            done += 1;
        }
    }
    Ok(done)
}

/// Re-seal everything of this project with `reseal` and commit with `audit`, in one transaction.
/// `queue` is the project's queue name (its waiting `mail.send` jobs hold sealed variables).
pub async fn rotate_sealed(
    db: &Db,
    queue: &str,
    reseal: Reseal<'_>,
    audit: Audit,
) -> ApiResult<Resealed> {
    let mut tx = db.begin().await?;
    let done = Resealed {
        smtp_password: smtp_password(&mut tx, reseal).await?,
        two_factor: sealed_column(&mut tx, reseal, &TWO_FACTOR).await?,
        provider_secrets: sealed_column(&mut tx, reseal, &PROVIDER_SECRETS).await?,
        webhook_secrets: sealed_column(&mut tx, reseal, &WEBHOOK_SECRETS).await?,
        messages: outbox_messages(&mut tx, reseal).await?
            + queued_messages(&mut tx, queue, reseal).await?,
    };
    let mut audit = audit;
    if let Some(Value::Object(after)) = audit.after.as_mut() {
        after.insert("smtp_password".into(), done.smtp_password.into());
        after.insert("two_factor_secrets".into(), done.two_factor.into());
        after.insert("provider_secrets".into(), done.provider_secrets.into());
        after.insert("webhook_secrets".into(), done.webhook_secrets.into());
        after.insert("messages".into(), done.messages.into());
    }
    commit(tx, &audit).await?;
    Ok(done)
}
