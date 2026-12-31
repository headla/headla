//! A stored session row as the session queries read it, and the `Session` it becomes.

use headla_core::*;
use sqlx::FromRow;

/// One row of `headla_sessions` with the columns of `columns!` and whether the session is still valid.
#[derive(FromRow)]
pub(super) struct Row {
    pub(super) token_hash: String,
    pub(super) id: String,
    pub(super) user_id: String,
    pub(super) valid: bool,
    pub(super) persistent: bool,
    pub(super) user_agent: String,
    pub(super) ip_address: Option<String>,
    pub(super) created: String,
    pub(super) last_active: String,
    pub(super) absolute_until: String,
    pub(super) token_version: i64,
}

impl From<Row> for Session {
    fn from(r: Row) -> Session {
        Session {
            token_hash: r.token_hash,
            id: r.id,
            user_id: r.user_id,
            valid: r.valid,
            user_agent: r.user_agent,
            ip_address: r.ip_address,
            created: r.created,
            last_active: r.last_active,
            absolute_until: r.absolute_until,
            persistent: r.persistent,
            token_version: r.token_version,
        }
    }
}
