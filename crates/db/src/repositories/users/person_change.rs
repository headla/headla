//! What a save of a person writes (issue #1156): only the fields the request changes. The statement leaves every other column as it is
//! stored, never as the request read it, so two saves at the same moment keep the values of both.

use headla_core::ApiResult;

use super::basis::Basis;
use super::user::email_taken;
use crate::repositories::auth::one_time::end_password_links;
use crate::{db_err, Tx};

/// The fields of the person `id` that a save writes; None leaves a field as it is stored.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct PersonChange<'a> {
    pub id: &'a str,
    pub email: Option<&'a str>,
    pub first_name: Option<&'a str>,
    pub last_name: Option<&'a str>,
    /// A new password also lifts the account lock.
    pub password_hash: Option<&'a str>,
    pub status: Option<&'a str>,
    /// The person used their invite: an account that is stored as invited becomes active, any other status stays (one that was suspended
    /// meanwhile stays suspended).
    pub accepts_invite: bool,
    /// The address the person has just proved they own. It is verified only when it is the stored address after the save. Without a
    /// proof an address stays verified until it changes.
    pub proven_address: Option<&'a str>,
}

impl<'a> PersonChange<'a> {
    /// A save of the person `id` that changes none of their fields.
    pub fn of(id: &'a str) -> PersonChange<'a> {
        PersonChange {
            id,
            ..PersonChange::default()
        }
    }
}

impl std::fmt::Debug for PersonChange<'_> {
    /// The password hash is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PersonChange")
            .field("id", &self.id)
            .field("email", &self.email)
            .field("first_name", &self.first_name)
            .field("last_name", &self.last_name)
            .field("password_hash", &self.password_hash.map(|_| "[redacted]"))
            .field("status", &self.status)
            .field("accepts_invite", &self.accepts_invite)
            .field("proven_address", &self.proven_address)
            .finish()
    }
}

/// The address and the password hash as they are stored. The lock lets a session made for the person meanwhile go on; a
/// link that is being stored takes the same lock, so it is stored before this save reads the links or after the save (issue #1390).
const STORED: &str =
    "SELECT email, password_hash FROM headla_users WHERE id = $1 FOR NO KEY UPDATE";

/// Every name on the right of a `=` is the stored value, read under the lock of the row.
const WRITE: &str = "UPDATE headla_users SET
        email = COALESCE($2, email),
        first_name = COALESCE($3, first_name),
        last_name = COALESCE($4, last_name),
        password_hash = COALESCE($5, password_hash),
        status = CASE WHEN $7 AND status = 'invited' THEN 'active' ELSE COALESCE($6, status) END,
        email_verified = COALESCE($8 = COALESCE($2, email), false) OR (email_verified AND email = COALESCE($2, email)),
        failed_sign_ins = CASE WHEN password_hash <> $5 THEN 0 ELSE failed_sign_ins END,
        locked_until = CASE WHEN password_hash <> $5 THEN NULL ELSE locked_until END
     WHERE id = $1";

/// Write the fields of `change` in the transaction `tx`, when the stored person is still as `basis` says (None: whatever is stored).
/// False when they are not, or when there is no such person: nothing is written then. A new password or a new address ends every open
/// reset and invite link of the person (issue #1294).
pub(super) async fn write(
    tx: &mut Tx,
    change: &PersonChange<'_>,
    basis: Option<Basis<'_>>,
) -> ApiResult<bool> {
    let stored: Option<(String, String)> = sqlx::query_as(STORED)
        .bind(change.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let Some((email, password_hash)) = stored else {
        return Ok(false);
    };
    if basis.is_some_and(|b| !b.holds(&email, &password_hash)) {
        return Ok(false);
    }
    // Under the lock of the person, as every link is stored: no link of the person is in an open transaction now.
    if changes(change.email, &email) || changes(change.password_hash, &password_hash) {
        end_password_links(tx, change.id).await?;
    }
    sqlx::query(WRITE)
        .bind(change.id)
        .bind(change.email)
        .bind(change.first_name)
        .bind(change.last_name)
        .bind(change.password_hash)
        .bind(change.status)
        .bind(change.accepts_invite)
        .bind(change.proven_address)
        .execute(&mut **tx)
        .await
        .map_err(email_taken(change.email.unwrap_or_default()))?;
    Ok(true)
}

/// Does a save that writes `new` (None: leaves the field) change the value `stored`?
fn changes(new: Option<&str>, stored: &str) -> bool {
    new.is_some_and(|new| new != stored)
}
