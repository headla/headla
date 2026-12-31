//! The switch "May use the admin" of a role (issue #1119). Who it lets in is `headla_access::panel_allowed`.

use headla_core::{ApiError, ApiResult, Role};

/// The Administrator role always may use the admin (issue #1119), so its switch cannot be turned off.
pub(super) fn check_switch(r: &Role, on: bool) -> ApiResult<()> {
    if r.is_superuser && !on {
        return Err(ApiError::field(
            "admin_access",
            "The built-in Administrator role can always use the admin.",
        ));
    }
    Ok(())
}
