//! The right panel of the project settings (issue #351), checked by `settings-page` (a helper of that step: it has no step of its own).

use crate::driver::Admin;

/// The right panel of the project settings (issue #351): the saved settings in words, then when they last changed and the server version
/// (a version number); the server page, which has nothing beside it, has no button for a panel.
pub(crate) async fn check(a: &Admin) -> Result<String, String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=settings-layout], .settings-layout").await?;
    if a.count("[data-testid=toggle-aside].active").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=aside-facts]").await?;
    let labels: Vec<String> = a.eval("[...document.querySelectorAll('[data-testid=aside-facts] dt')].map(d => d.innerText.trim())").await?;
    let values: Vec<String> = a.eval("[...document.querySelectorAll('[data-testid=aside-facts] dd')].map(d => d.innerText.trim())").await?;
    a.click("[data-testid=toggle-aside]").await?;
    // Issue #423: the sending-email status is the last fact (it was picked by its translated label), and every fact has its value.
    if labels.last().map(String::as_str) != Some("Sending email") || values.len() != labels.len() {
        return Err(format!("the settings panel does not end with whether sending email is set up: {labels:?} with {values:?}"));
    }
    // The panel opens with when the settings last changed and by whom, then the server version (a number), and repeats no saved value.
    let head = labels.iter().take(3).map(String::as_str).collect::<Vec<_>>();
    let server = labels.iter().position(|l| l == "Server version");
    let version_ok = server.and_then(|i| values.get(i)).is_some_and(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()) && v.contains('.'));
    let repeats = labels.iter().any(|l| l == "Project name" || l == "Default language" || l == "Minimum password length");
    if head != ["Last changed", "Changed by", "Server version"] || !version_ok || repeats || values.iter().any(|v| v.is_empty() || v.contains("undefined") || v.contains("[object")) {
        return Err(format!("the settings panel shows {labels:?} with {values:?} (last changed, changed by, the server version as a number, no saved value repeated)"));
    }
    let heights: Vec<f64> = a.eval("[...document.querySelectorAll('[data-testid=aside-facts] dd')].map(d => d.getBoundingClientRect().height)").await?;
    if heights.iter().any(|h| *h > 24.0) {
        return Err(format!("a fact of the settings panel wraps onto a second line (row heights {heights:?})"));
    }
    a.goto("/admin/server").await?;
    a.wait("[data-testid=page-title]").await?;
    if a.count("[data-testid=toggle-aside]").await != 0 {
        return Err("the server page has a button for a right panel it does not have".into());
    }
    Ok(format!("the settings panel ends with when the settings last changed and the server version ({})", values.last().cloned().unwrap_or_default()))
}
