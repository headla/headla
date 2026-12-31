//! An invite that is sent again (issue #1409): its link is stored only while the account is still invited.

use super::role_change::{hold_as_checked, Checked};
use crate::{db_err, log_only, Db};
use headla_core::{ApiError, ApiResult, Audit, INVITE_ACCEPTED};

/// The status as it is stored. The lock is the one of a save of the person, so a save that accepts the first invite at the same moment
/// either ends before this read or waits for the new link and ends it.
const STATUS: &str = "SELECT status FROM headla_users WHERE id = $1 FOR NO KEY UPDATE";

/// Store `audit` with the link and the message it carries. Refused, and nothing is written, when the roles are not as `checked` (409),
/// when the person is no longer invited (409) and when there is no such person (403).
pub(super) async fn send_again(
    db: &Db,
    id: &str,
    checked: &Checked,
    audit: &Audit,
) -> ApiResult<()> {
    let mut tx = db.begin().await?;
    hold_as_checked(&mut tx, id, checked).await?;
    let status: Option<String> = sqlx::query_scalar(STATUS)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    if status.ok_or_else(ApiError::forbidden)? != "invited" {
        return Err(ApiError::conflict(INVITE_ACCEPTED));
    }
    log_only(tx, audit).await
}
