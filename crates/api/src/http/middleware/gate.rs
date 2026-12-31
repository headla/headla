//! The first-run gate: until the project has a superuser, every API request is
//! refused (`SETUP_REQUIRED`) except the setup endpoint and the liveness ping.

use crate::http::error::ApiError;
use crate::http::state::AppState;
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

/// The paths that answer while the project is not set up.
pub fn open_during_setup(path: &str) -> bool {
    matches!(path, "/setup" | "/server/ping")
}

pub async fn require_setup(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !open_during_setup(req.uri().path()) {
        state.services.setup.require_done().await?;
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_setup_and_ping_answer_before_setup() {
        assert!(open_during_setup("/setup"));
        assert!(open_during_setup("/server/ping"));
        for closed in [
            "/",
            "/items/articles",
            "/auth/login",
            "/settings",
            "/server/health",
            "/setup/x",
        ] {
            assert!(!open_during_setup(closed), "{closed}");
        }
    }
}
