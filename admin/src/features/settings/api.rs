//! `/settings` (one endpoint for every setting) and `/server/*`: health.

use crate::api::typed::{public, public_bare, read, send, send_only};
use crate::app::state::AppState;
use headla_wire::settings::{
    Health, ServerInfo, Settings, SettingsChange, TestMail, TestMailQueued,
};

/// The project's name, and whether it is a demo project (made with `--demo`).
pub async fn project_info(st: AppState) -> Result<(String, bool), String> {
    let info: ServerInfo = read(st, "/server/info").await?;
    let name = Some(info.project.project_name)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Headla".into());
    Ok((name, info.demo))
}

/// The settings the signed-in person may see.
pub async fn all(st: AppState) -> Result<Settings, String> {
    read(st, "/settings").await
}

/// Change settings: the body holds only what changes.
pub async fn save(st: AppState, body: &SettingsChange) -> Result<(), String> {
    send_only(st, "PATCH", "/settings", body).await
}

/// Public: the settings anyone may read, signed out too (the sign-in picture and its side among them). Empty when they can't be
/// read.
pub async fn appearance() -> Settings {
    public("/settings").await.unwrap_or_default()
}

/// Public: the project's default time zone (issue #109); an error when the settings cannot be read, so the caller keeps the one it
/// knows.
pub async fn default_time_zone() -> Result<Option<String>, String> {
    let s: Settings = public("/settings").await?;
    Ok(s.default_time_zone.flatten())
}

/// Queue a test email (to `to`, or the signed-in person when empty); returns the address.
pub async fn send_test(st: AppState, to: &str) -> Result<String, String> {
    let body = TestMail {
        to: Some(to.trim().to_string()).filter(|t| !t.is_empty()),
    };
    let queued: TestMailQueued = send(st, "POST", "/settings/mail/test", &body).await?;
    Ok(queued.to)
}

/// `/server/health` (public).
pub async fn health() -> Result<Health, String> {
    public_bare("/server/health").await
}

/// The version of the server, as `/server/info` gives it (issue #351: the settings panel shows it); None for a person who may not read
/// every setting (issue #1374).
pub async fn server_version(st: AppState) -> Result<Option<String>, String> {
    let info: ServerInfo = read(st, "/server/info").await?;
    Ok(info.version)
}
