//! Issue #512: an entry of an item's history opens in the same details panel as a row of the Activity page. Two changes are made to
//! one author (a change and its undo, so the item reads as before); the item page's history lists them. Each entry is clicked: the
//! panel shows that entry's own change, the clicked entry is marked, and the panel closes by Escape and by the button, the keyboard
//! going back to the entry. The closest step is `activity_panel` (a person's Activity tab), which clicks table rows; a history is a list
//! of buttons in the panel itself, so it has its own checks.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::json;

const ENTRY: &str = "[data-testid=history-entry]";
const TITLE: &str = "[data-testid=aside-title]";
const ITEM: &str = "/items/authors/1";
/// The bio the demo seeds, which the second change puts back.
const BIO: &str = "Writes about design systems and type.";

crate::steps::auto_step!("history-panel", 398, |c, r| {
    let Some(a) = c.admin else { return };
    match check(a, c.target).await {
        Ok(d) => r.record("history-panel", true, d),
        Err(e) => r.record("history-panel", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Change the bio twice as the admin, the second change being the undo of the first.
async fn seed(t: &Target) -> Result<(), String> {
    let admin = t.admin().await;
    for bio in ["Writes about design systems, type and colour.", BIO] {
        let r = t.call(Request::new("PATCH", ITEM).token(admin.as_deref()).body(json!({ "bio": bio }))).await;
        if r.status != 200 {
            return Err(format!("the change of {ITEM}: {} {}", r.status, r.text));
        }
    }
    Ok(())
}

/// The id of history entry `n`, and the text of the changes the panel shows once it is clicked.
async fn show(a: &Admin, n: usize) -> Result<(String, String), String> {
    let id: String = a.eval(&format!("document.querySelectorAll({ENTRY:?})[{n}]?.dataset.id || ''")).await?;
    if id.is_empty() {
        return Err(format!("the history has no entry {n}"));
    }
    a.click(&format!("{ENTRY}[data-id=\"{id}\"]")).await?;
    a.wait("[data-testid=aside-selection]").await?;
    a.settled().await?;
    let pressed: i64 = a.count(&format!("{ENTRY}[aria-pressed=true]")).await as i64;
    let mine: bool = a.eval(&format!("document.querySelector({ENTRY:?} + '[data-id=\"{id}\"]').getAttribute('aria-pressed') === 'true'")).await?;
    if pressed != 1 || !mine {
        return Err(format!("history entry {n} is not the one marked as picked ({pressed} marked)"));
    }
    let title: String = a.eval(&format!("document.querySelector({TITLE:?})?.textContent.trim() || ''")).await?;
    let changes: String = a.eval("document.querySelector('[data-testid=aside-changes]')?.innerText || ''").await?;
    if title.is_empty() || !changes.contains("Bio") || !changes.contains("BEFORE") && !changes.to_lowercase().contains("before") {
        return Err(format!("history entry {n}: the panel's title is {title:?} and its changes {changes:?}"));
    }
    Ok((id, changes))
}

/// Close the panel with `how`: the entry shown is let go, the panel stays on the item and the keyboard is on the entry again.
async fn closes(a: &Admin, how: &str, id: &str) -> Result<(), String> {
    super::activity_panel::close_panel(a, how).await?;
    a.wait_until("the entry to be let go", "!document.querySelector('[data-testid=aside-selection]')").await?;
    a.wait_until("the keyboard on the entry", &format!("document.activeElement?.dataset?.id === {id:?}")).await
        .map_err(|e| format!("after {how} the keyboard is not on the history entry: {e}"))?;
    if a.count("[data-testid=aside-details]").await == 0 {
        return Err(format!("after {how} the panel does not show the item again"));
    }
    Ok(())
}

/// The same Escape in a tablet window (901 to 1199 px), where the panel slides over the page: the window shortcut for Escape must not
/// close the whole panel after the panel went back to its own view (#1186). It extends the checks above; they run at the wide size.
async fn tablet(a: &Admin) -> Result<(), String> {
    a.resize(1000, 800).await?;
    let said = tablet_escape(a).await;
    a.clear_size().await?;
    said
}

async fn tablet_escape(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/authors/1").await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.wait(ENTRY).await?;
    a.settled().await?;
    let (id, _) = show(a, 0).await?;
    closes(a, "Escape", &id).await.map_err(|e| format!("at 1000 px: {e}"))?;
    let open: bool = a.eval("document.querySelector('[data-testid=app-shell]').classList.contains('aside-open')").await?;
    if open { Ok(()) } else { Err("at 1000 px Escape on a history entry closed the whole panel".into()) }
}

async fn check(a: &Admin, t: &Target) -> Result<String, String> {
    seed(t).await?;
    a.goto("/admin/content/authors/1").await?;
    if a.count("[data-testid=aside-item]").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait(ENTRY).await?;
    a.settled().await?;
    let (first, one) = show(a, 0).await?;
    let (second, other) = show(a, 1).await?;
    if first == second || one == other {
        return Err("two history entries show the same change: the panel did not follow the click".into());
    }
    closes(a, "Escape", &second).await?;
    show(a, 0).await?;
    closes(a, "button", &first).await?;
    tablet(a).await?;
    Ok("two history entries each open their own change in the shared panel".into())
}
