//! The shared popover on a short window (issue #99; WAI-ARIA Authoring Practices "Menu Button" and
//! "Dialog" patterns; WCAG 2.2 SC 2.1.1, 2.4.11): the Columns panel opens on a list of one row and
//! on a list of six, in a window 700 px high, and everything in it (the three row heights, Reset,
//! Done) is inside the window and can be clicked. The row height changes and changes back with the
//! mouse and with the keyboard; Escape closes the panel and gives the focus back to its button. The same
//! window then opens a dialog (issue #208: the focus code is in `admin/src/platform`): the focus moves into
//! it, Tab goes round inside it without leaving, and Escape gives the focus back to the button that opened it.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("popover", 210)];

/// Is the element inside the window and the first thing at its middle (so a click reaches it)?
fn reachable(selector: &str) -> String {
    format!(
        "(() => {{ const el = document.querySelector({selector:?}); if (!el) return 'missing'; \
         const r = el.getBoundingClientRect(); \
         if (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight) return 'outside the window: ' + [r.left, r.top, r.right, r.bottom].map(Math.round).join(','); \
         const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
         return top && el.contains(top) ? 'ok' : 'covered by ' + (top ? top.className : 'nothing'); }})()"
    )
}

const DENSITY: &str =
    "document.querySelector('[data-testid=table-card]').className.match(/density-(\\w+)/)[1]";

/// Every part of the open panel can be reached.
async fn all_reachable(a: &Admin) -> Result<usize, String> {
    let names: Vec<String> = a
        .eval(
            "[...document.querySelectorAll('[data-testid^=density-]')].map(b => b.dataset.testid)",
        )
        .await?;
    let mut targets = vec!["[data-testid=columns-popover]".to_string()];
    targets.extend(names.iter().map(|n| format!("[data-testid={n}]")));
    targets.push("[data-testid=columns-reset]".into());
    targets.push("[data-testid=columns-done]".into());
    for target in &targets {
        let state: String = a.eval(&reachable(target)).await?;
        if state != "ok" {
            return Err(format!("{target}: {state}"));
        }
    }
    Ok(names.len())
}

/// Change the row height to each other value with the mouse, then back.
async fn by_mouse(a: &Admin) -> Result<String, String> {
    let start: String = a.eval(DENSITY).await?;
    let names: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid^=density-]')].map(b => b.dataset.testid.slice(8))")
        .await?;
    for name in names.iter().filter(|n| **n != start) {
        a.click(&format!("[data-testid=density-{name}]")).await?;
        a.wait_until(
            "the row height to change",
            &format!("{DENSITY} === {name:?}"),
        )
        .await?;
    }
    a.click(&format!("[data-testid=density-{start}]")).await?;
    a.wait_until(
        "the row height to change back",
        &format!("{DENSITY} === {start:?}"),
    )
    .await?;
    Ok(format!(
        "{} row heights by mouse and back to {start}",
        names.len()
    ))
}

/// Change the row height with Tab-free keyboard use: focus a button, press Enter, then Space.
async fn by_keyboard(a: &Admin) -> Result<(), String> {
    let start: String = a.eval(DENSITY).await?;
    let other: String = a
        .eval(&format!("[...document.querySelectorAll('[data-testid^=density-]')].map(b => b.dataset.testid.slice(8)).find(n => n !== {start:?})"))
        .await?;
    for key in ["Enter", "Space"] {
        a.eval::<bool>(&format!(
            "(document.querySelector('[data-testid=density-{other}]').focus(), true)"
        ))
        .await?;
        a.press(key).await?;
        a.wait_until(
            "the row height by keyboard",
            &format!("{DENSITY} === {other:?}"),
        )
        .await?;
        a.eval::<bool>(&format!(
            "(document.querySelector('[data-testid=density-{start}]').focus(), true)"
        ))
        .await?;
        a.press(key).await?;
        a.wait_until(
            "the row height back by keyboard",
            &format!("{DENSITY} === {start:?}"),
        )
        .await?;
    }
    Ok(())
}

/// Escape closes the panel and the focus is on its button again.
async fn escape(a: &Admin) -> Result<(), String> {
    a.press("Escape").await?;
    a.wait_until(
        "Escape to close the panel",
        "!document.querySelector('[data-testid=columns-popover]')",
    )
    .await?;
    a.wait_until(
        "the focus to return to the Columns button",
        "document.activeElement === document.querySelector('[data-testid=columns-menu]')",
    )
    .await
}

/// Open the Columns panel with the keyboard (Enter on its button), check it, change the height
/// both ways, close it with Escape.
async fn one_list(a: &Admin, what: &str) -> Result<String, String> {
    a.eval::<bool>("(document.querySelector('[data-testid=columns-menu]').focus(), true)")
        .await?;
    a.press("Enter").await?;
    a.wait("[data-testid=columns-popover]").await?;
    let first: String = a
        .eval("document.activeElement?.closest('[data-testid=columns-popover]') ? 'inside' : 'outside'")
        .await?;
    if first != "inside" {
        return Err(format!(
            "{what}: the focus did not move into the open panel"
        ));
    }
    let n = all_reachable(a).await.map_err(|e| format!("{what}: {e}"))?;
    let mouse = by_mouse(a).await.map_err(|e| format!("{what}: {e}"))?;
    by_keyboard(a).await.map_err(|e| format!("{what}: {e}"))?;
    escape(a).await.map_err(|e| format!("{what}: {e}"))?;
    Ok(format!("{what}: panel and its {n} row heights, Reset and Done inside the window and clickable; {mouse}; keyboard Enter and Space; Escape returns the focus"))
}

const IN_DIALOG: &str = "!!document.activeElement?.closest('[role=dialog]')";

/// Open the "Create API token" dialog from the keyboard: the focus goes in, Tab stays in, Escape gives it back.
async fn dialog_focus(a: &Admin) -> Result<String, String> {
    a.goto("/admin/tokens").await?;
    a.wait("[data-testid=new-token]").await?;
    super::a11y::token_dialog(a, IN_DIALOG).await?;
    let stops: usize = a
        .eval("document.querySelectorAll('[role=dialog] button:not([disabled]), [role=dialog] input:not([disabled]), [role=dialog] select:not([disabled]), [role=dialog] textarea:not([disabled]), [role=dialog] a[href], [role=dialog] [tabindex]:not([tabindex=\"-1\"])').length")
        .await?;
    for press in 1..=stops + 2 {
        a.press("Tab").await?;
        a.frames(2).await?;
        if !a.eval::<bool>(IN_DIALOG).await? {
            return Err(format!(
                "Tab {press} left the dialog (it has {stops} stops)"
            ));
        }
    }
    a.press("Escape").await?;
    a.wait_until(
        "Escape to close the dialog and give the focus back",
        "!document.querySelector('[role=dialog]') && document.activeElement?.dataset.testid === 'new-token'",
    )
    .await?;
    Ok(format!("the dialog took the focus, {} Tab presses over its {stops} stops stayed inside, and Escape returned the focus to the button that opened it", stops + 2))
}

async fn run(a: &Admin) -> Result<String, String> {
    a.resize(1440, 700).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let rows: usize = a.count("[data-testid=item-row]").await;
    let many = one_list(a, &format!("a list of {rows} rows")).await?;
    a.set_value("[data-testid=search]", "roadmap").await?;
    a.wait_until(
        "the list to narrow to one row",
        "document.querySelectorAll('[data-testid=item-row]').length === 1",
    )
    .await?;
    let one = one_list(a, "a list of 1 row").await?;
    let dialog = dialog_focus(a).await?;
    Ok(format!("window 1440x700: {many}; {one}; {dialog}"))
}

pub(crate) async fn popover(a: &Admin, r: &mut Report) {
    match run(a).await {
        Ok(d) => r.record("popover", true, d),
        Err(e) => r.record("popover", false, e),
    }
}
