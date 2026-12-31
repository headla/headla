//! Importing a custom theme from a file (issue #228): the whole path in the browser. A person chooses a file in the file input of the
//! theme editor and the editor takes it: a good theme fills the colours and can be saved, a theme that fails contrast is marked and
//! cannot be saved, and a file that is not a theme leaves the colours as they were and says so. The driver gives the input its file
//! with `Admin::choose_file` (the browser's own file chooser cannot be used). Reading the file is also covered by the unit tests of
//! `imported` (the admin) and `CustomTheme::parse` (core).
//!
//! The closest step is `themes` (theme.rs), which opens the same editor; it is at the 300-line limit, so this is a step of its own
//! and runs after it (the precedent is `theme-refused`). Export is not clicked: a download would land in the downloads folder.

use crate::driver::Admin;
use serde_json::json;

crate::steps::auto_step!("theme-import", 396, |c, r| {
    let Some(a) = c.admin else { return };
    match imports(a).await {
        Ok(d) => r.record("theme-import", true, d),
        Err(e) => r.record("theme-import", false, format!("{e} (at {})", a.path().await)),
    }
});

const INPUT: &str = "[data-testid=theme-import]";
const ACCENT: &str = "[data-testid=colour-accent-text]";

/// A theme file in the format the editor exports: the light base with the given accent and text colours.
fn theme_file(accent: &str, text: &str) -> String {
    json!({
        "version": 1,
        "base": "light",
        "colours": {
            "accent": accent, "background": "#f4f6fa", "surface": "#ffffff", "text": text,
            "border": "#7a869b", "success": "#237a35", "warning": "#b34700", "danger": "#c92a2a",
        }
    })
    .to_string()
}

async fn accent(a: &Admin) -> Result<String, String> {
    a.eval(&format!("document.querySelector('{ACCENT}').value"))
        .await
}

async fn save_is_off(a: &Admin) -> Result<bool, String> {
    a.eval("document.querySelector('[data-testid=theme-save]').disabled")
        .await
}

/// A good theme: the colours are taken, every pair passes, and Save is on.
async fn good(a: &Admin) -> Result<(), String> {
    let _file = a
        .choose_text_file(INPUT, "good-theme.json", &theme_file("#0f5f4f", "#0b0f17"))
        .await?;
    a.wait_until(
        "the accent of the imported theme",
        &format!("document.querySelector('{ACCENT}').value === '#0f5f4f'"),
    )
    .await?;
    a.wait("[data-testid=theme-passes]").await?;
    if save_is_off(a).await? {
        return Err("a good imported theme left Save off".into());
    }
    Ok(())
}

/// A theme that fails contrast: it is taken and its pair is marked with the ratio, and Save is off.
async fn failing(a: &Admin) -> Result<(), String> {
    let _file = a
        .choose_text_file(INPUT, "failing-theme.json", &theme_file("#145a8a", "#dddddd"))
        .await?;
    a.wait("[data-testid=theme-failing]").await?;
    let mark = a.text("[data-testid=colour-text-marks]").await?;
    if !mark.contains("needs 4.5:1") || !save_is_off(a).await? {
        return Err(format!(
            "failing theme: mark \"{mark}\", save off {}",
            save_is_off(a).await?
        ));
    }
    Ok(())
}

/// A file that is not a theme: the message is shown and the colours are those of the last theme taken.
async fn not_a_theme(a: &Admin) -> Result<(), String> {
    let _file = a
        .choose_text_file(INPUT, "not-a-theme.json", "this is not json")
        .await?;
    let said = a
        .text_when("[data-testid=error-alert]", |t| {
            t.contains("The file is not a theme")
        })
        .await?;
    let kept = accent(a).await?;
    if kept != "#145a8a" {
        return Err(format!("a file that is not a theme changed the accent to {kept} (message \"{said}\")"));
    }
    Ok(())
}

async fn imports(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=appearance-section]").await?;
    a.click("[data-testid=theme-customise-button]").await?;
    a.wait("[data-testid=theme-editor]").await?;
    let result = async {
        good(a).await?;
        failing(a).await?;
        not_a_theme(a).await
    }
    .await;
    let cancel = a.click("[data-testid=theme-cancel]").await;
    match (result, cancel) {
        (Err(e), Err(c)) => return Err(format!("{e}; the Cancel click also failed: {c}")),
        (Err(e), Ok(_)) => return Err(e),
        (Ok(_), Err(c)) => return Err(c),
        (Ok(_), Ok(_)) => {}
    }
    Ok("the theme editor took a good file through its file input (colours filled, Save on), marked a file that fails contrast with its ratio and kept Save off, and showed a message for a file that is not a theme without changing the colours".into())
}
