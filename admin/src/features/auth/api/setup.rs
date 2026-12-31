//! `/setup`: whether the project still needs its first-run setup, and the setup itself.

use crate::api::typed::{read, send_only};
use crate::app::state::AppState;
use headla_wire::tokens::{NewSetup, SetupStatus};

/// True while the project has no superuser. A server that can't say counts as
/// "no": the sign-in page then shows its own error.
pub async fn needed(st: AppState) -> bool {
    read::<SetupStatus>(st, "/setup")
        .await
        .map(|s| s.needed)
        .unwrap_or(false)
}

/// Name the project and make its first superuser.
pub async fn complete(
    st: AppState,
    project_name: &str,
    email: &str,
    password: &str,
    check_breached: bool,
) -> Result<(), String> {
    let body = NewSetup {
        project_name: project_name.to_string(),
        email: email.to_string(),
        password: password.to_string(),
        check_breached_passwords: check_breached.then_some(true),
    };
    send_only(st, "POST", "/setup", &body).await
}
