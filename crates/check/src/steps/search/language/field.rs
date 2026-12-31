//! The "Search by words" switch of a long text in the field editor (issue #293): offered off, on its own row, with a hint that names the
//! search language of the collection by its name ("English"), in straight quotes like the other hints and with no technical word. Switched
//! on and saved, the API shows the field with `full_text` on. While Include in search is off, or the field is hidden, the switch is disabled
//! and off with a line that says why (issue #1008, pictures in `shots/review-1008/`). Pictures of the switch at 1440 and 390 px go to `shots/review-293/`.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::Value;
use std::path::Path;

/// Where the pictures go.
const SHOTS: &str = "shots/review-293";

/// The switch with its hint, for the pictures.
const OPTION: &str = "document.querySelector('[data-testid=field-full-text-option]')";

/// The switch: its label, whether it is on, the hint under it, its height, and whether it sits in the grid of the other switches.
const SWITCH: &str = "(() => { const s = document.querySelector('[data-testid=field-full-text]'); \
  const h = document.querySelector('[data-testid=field-full-text-hint]'); if (!s || !h) return null; \
  return [s.innerText.trim(), s.getAttribute('aria-checked') === 'true', h.textContent.replace(/[\\u2066-\\u2069]/g, '').trim(), \
    s.getBoundingClientRect().height, s.closest('.switch-grid') !== null]; })()";

/// The switch as the dialog draws it: "Search by words", in the state `on`, its hint naming English, at least 44 px high on a phone.
async fn drawn(a: &Admin, on: bool, phone: bool) -> Result<String, String> {
    a.settled().await?;
    let found: Option<(String, bool, String, f64, bool)> = a.eval(SWITCH).await?;
    let (label, checked, hint, height, in_grid) = found.ok_or("the long text has no Search by words switch")?;
    if label != "Search by words" || checked != on || in_grid {
        return Err(format!("the switch says {label:?}, on {checked}, in the grid {in_grid}"));
    }
    let technical = ["SQL", "PostgreSQL", "tsvector", "configuration", "simple", "model-", "\u{201c}"];
    if !hint.contains("English") || technical.iter().any(|w| hint.contains(w)) {
        return Err(format!("the hint of the switch reads {hint:?}"));
    }
    if phone && height < 44.0 {
        return Err(format!("the switch is {height} px high on a phone"));
    }
    Ok(hint)
}

/// Where the pictures of the disabled switch go.
const OFF_SHOTS: &str = "shots/review-1008";

/// The dialog, for the picture of the disabled switch under Include in search (at 1440 px; on a phone the switch is below the window).
const WITH_SEARCH: &str = "document.querySelector('[data-testid=field-modal] .modal-body') ?? document.querySelector('[data-testid=field-modal]')";

/// Wait until the switch is disabled (`off`) or not, is on (`on`) or not, and its line says `note`.
async fn says(a: &Admin, what: &str, (off, on): (bool, bool), note: &str) -> Result<(), String> {
    let state = format!(
        "(() => {{ const s = document.querySelector('[data-testid=field-full-text]'); const h = document.querySelector('[data-testid=field-full-text-hint]'); \
          return !!s && !!h && s.disabled === {off} && s.getAttribute('aria-checked') === '{on}' && h.textContent.includes('{note}'); }})()"
    );
    a.wait_until(what, &state).await
}

/// Issue #1008: with Search by words chosen, switching Include in search off, or hiding the field, disables the switch and shows it off with the
/// reason; switched on again, the choice is back. Leaves the switch on, as it was found.
async fn only_while_searched(a: &Admin) -> Result<(), String> {
    const HINT: &str = "Finds the words of this text";
    std::fs::create_dir_all(OFF_SHOTS).map_err(|e| e.to_string())?;
    says(a, "Search by words on", (false, true), HINT).await?;
    a.click("[data-testid=field-searchable]").await?;
    says(a, "Search by words disabled while the search is off", (true, false), "switch on Include in search first").await?;
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.settled().await?;
        let high: f64 = a.eval("document.querySelector('[data-testid=field-full-text]').getBoundingClientRect().height").await?;
        if width == 390 && high < 44.0 {
            return Err(format!("the disabled switch is {high} px high on a phone"));
        }
        if width == 1440 {
            a.screenshot_of(WITH_SEARCH, Path::new(&format!("{OFF_SHOTS}/search-off-1440.png"))).await?;
        }
        a.screenshot_of(OPTION, Path::new(&format!("{OFF_SHOTS}/switch-off-{width}.png"))).await?;
    }
    a.resize(1440, 900).await?;
    a.click("[data-testid=field-searchable]").await?;
    says(a, "Search by words back on", (false, true), HINT).await?;
    a.click("[data-testid=field-hidden]").await?;
    says(a, "Search by words disabled while the field is hidden", (true, false), "hidden in tables").await?;
    a.click("[data-testid=field-hidden]").await?;
    a.click("[data-testid=field-searchable]").await?;
    says(a, "Search by words on for the shown field", (false, true), HINT).await
}

/// Open the dialog of `body` in `coll`, check the switch and take its pictures, switch it on and save; what the hint says.
pub async fn switched_on(a: &Admin, t: &Target, token: &str, coll: &str) -> Result<String, String> {
    std::fs::create_dir_all(SHOTS).map_err(|e| e.to_string())?;
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/model/{coll}")).await?;
    a.wait("[data-testid=field-edit-body]").await?;
    a.click("[data-testid=field-edit-body]").await?;
    a.wait("[data-testid=field-full-text]").await?;
    let hint = drawn(a, false, false).await?;
    a.screenshot_of(OPTION, Path::new(&format!("{SHOTS}/field-1440.png"))).await?;
    a.resize(390, 844).await?;
    drawn(a, false, true).await?;
    a.screenshot_of(OPTION, Path::new(&format!("{SHOTS}/field-390.png"))).await?;
    a.resize(1440, 900).await?;
    a.click("[data-testid=field-full-text]").await?;
    drawn(a, true, false).await?;
    only_while_searched(a).await?;
    a.click("[data-testid=field-save]").await?;
    a.wait_until("the dialog to close", "!document.querySelector('[data-testid=field-modal]')").await?;
    let field = t.send(Some(token), "GET", &format!("/fields/{coll}/body"), Value::Null).await;
    if field.data()["meta"]["full_text"] != true {
        return Err(format!("after the save the field says {}", field.text));
    }
    Ok(format!("the switch is offered off with the hint {hint:?}, disabled while the field is not searched, and saved on"))
}
