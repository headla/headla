//! What no grant gives (issue #1850): what decides who can sign in is changed by an administrator only.

use headla_core::{ApiError, ApiResult, Caller};

/// 403 unless `caller` is an administrator: a signed-in one, or an API token with such a role. `what` names what only an administrator
/// changes, in the sentence of the refusal.
pub(crate) fn require_administrator(caller: &Caller, what: &str) -> ApiResult<()> {
    if caller.superuser {
        return Ok(());
    }
    Err(ApiError::ForbiddenBecause(format!(
        "Only an administrator can change {what}."
    )))
}
