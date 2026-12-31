//! The presses of the action and feedback demos (issue #407): the copy buttons say "Copied" (the icon-only one by its name) and go
//! back; the closable alert goes when closed; a message raised from the gallery closes from the keyboard before its time, and its
//! close button is outside the live regions; a search on a later page shows its matches from the first page; and a density the viewer
//! picks for the gallery table is kept when the page opens again.

use super::gallery;
use crate::driver::Admin;

/// The table card of the first gallery table.
const CARD: &str = "document.querySelector('[data-testid=g-table-search]').closest('[data-testid=table-card]')";

/// The text and colour of the copy button now.
async fn copy_state(a: &Admin) -> Result<String, String> {
    a.eval("(() => { const b = document.querySelector('[data-testid=g-copy]'); return b.innerText.trim() + ' ' + getComputedStyle(b).color; })()").await
}

/// The copy button says "Copied" in green, its icons are one size, and it goes back to "Copy".
async fn copy(a: &Admin) -> Result<(), String> {
    let green: String = a.eval("(() => { const p = document.createElement('i'); p.style.color = 'var(--green)'; document.body.appendChild(p); const c = getComputedStyle(p).color; p.remove(); return c; })()").await?;
    let size = "document.querySelector('[data-testid=g-copy] svg').getBoundingClientRect().width";
    let before: f64 = a.eval(size).await?;
    a.click("[data-testid=g-copy]").await?;
    a.wait_until("the copy button to say it copied", "document.querySelector('[data-testid=g-copy]').innerText.includes('Copied')").await?;
    let copied = copy_state(a).await?;
    let after: f64 = a.eval(size).await?;
    if !copied.ends_with(&green) || (before - after).abs() > 0.5 {
        return Err(format!("the copy button after a copy is \"{copied}\" (want the words in {green}); its icon went from {before} to {after} px"));
    }
    a.wait_until("the copy button to go back", "document.querySelector('[data-testid=g-copy]').innerText.trim() === 'Copy'").await
}

/// The icon-only copy button: its name (the tooltip shows the name, never a native title) says "Copied" after a press, then "Copy" again.
async fn copy_icon(a: &Admin) -> Result<(), String> {
    let button = "document.querySelector('[data-testid=g-copy-icon]')";
    let named = |word: &str| format!("{button}.getAttribute('aria-label') === {word:?}");
    a.click("[data-testid=g-copy-icon]").await?;
    let now = format!("{button}.outerHTML.slice(0, 300)");
    if let Err(e) = a.wait_until("the icon-only copy button to be named Copied", &named("Copied")).await {
        let html: String = a.eval(&now).await.unwrap_or_default();
        return Err(format!("{e}; the button is {html}"));
    }
    let title: bool = a.eval(&format!("{button}.hasAttribute('title')")).await?;
    if title {
        return Err("the icon-only copy button has a native title beside its name".into());
    }
    a.wait_until("the icon-only copy button to be named Copy again", &named("Copy")).await
}

/// The closable alert goes when its close button is pressed, and the gallery brings it back.
async fn close_alert(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=g-alert-closable-close]").await?;
    a.wait_until("the closed alert to go", "!document.querySelector('[data-testid=g-alert-closable]')").await?;
    a.click("[data-testid=g-alert-reopen]").await?;
    a.wait("[data-testid=g-alert-closable]").await
}

/// A message raised from the gallery: its close button is outside the live regions, and Enter on it takes the message away.
async fn close_message(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=g-notify]").await?;
    a.wait("[data-testid=toast] .notification-close").await?;
    let apart: bool = a
        .eval(
            "(() => { const b = document.querySelector('[data-testid=toast] .notification-close'); \
             const said = document.querySelector('[data-testid=live-polite]').innerText; \
             return !b.closest('[aria-live]') && b.tabIndex >= 0 && !!b.getAttribute('aria-label') && said.includes('A message from the gallery') && !said.includes('Close'); })()",
        )
        .await?;
    if !apart {
        return Err("the close button of a message is inside a live region, out of the tab order or unnamed, or the region does not say only the message".into());
    }
    a.eval::<bool>("(document.querySelector('[data-testid=toast] .notification-close').focus(), true)").await?;
    a.press("Enter").await?;
    a.frames(3).await?;
    let left: u32 = a.eval("document.querySelectorAll('[data-testid=toast]').length").await?;
    if left == 0 {
        Ok(())
    } else {
        Err("a message is still there after Enter on its close button".into())
    }
}

/// On page 2 of the gallery table, a search that matches one person on page 1 shows that person, on page 1.
async fn search_from_page_two(a: &Admin) -> Result<(), String> {
    a.eval::<bool>(&format!("([...{CARD}.querySelectorAll('.page-btn')].find((b) => b.innerText.trim() === '2').click(), true)")).await?;
    a.wait_until("page 2 of the table", &format!("{CARD}.querySelector('.page-btn.active')?.innerText.trim() === '2'")).await?;
    a.set_value("[data-testid=g-table-search]", "Turing").await?;
    // One match needs no pages, so the pager goes; left on page 2 the table would show no row.
    let shown = format!(
        "(() => {{ const rows = [...{CARD}.querySelectorAll('.dt-body-row')]; return rows.length === 1 && rows[0].innerText.includes('Alan Turing'); }})()"
    );
    a.wait_until("the one match", &shown).await?;
    a.set_value("[data-testid=g-table-search]", "").await?;
    a.wait_until(
        "all the people again from page 1",
        &format!("{CARD}.querySelector('.page-btn.active')?.innerText.trim() === '1'"),
    )
    .await
}

/// The density of the gallery table's card now.
fn density_is(name: &str) -> String {
    format!("{CARD}.className.includes('density-{name}')")
}

/// Pick a density in the Columns menu of the first gallery table.
async fn pick_density(a: &Admin, name: &str) -> Result<(), String> {
    a.click("[data-testid=gallery-table] [data-testid=columns-menu]").await?;
    a.click(&format!("[data-testid=columns-popover] [data-testid=density-{name}]")).await?;
    a.wait_until("the picked density", &density_is(name)).await?;
    a.click("[data-testid=columns-popover] [data-testid=columns-done]").await
}

/// The gallery table starts compact; a density the viewer picks stays when the page opens again.
async fn density_kept(a: &Admin) -> Result<(), String> {
    a.wait_until("the gallery table to start compact", &density_is("compact")).await?;
    pick_density(a, "comfortable").await?;
    gallery(a).await?;
    let kept: bool = a.eval(&density_is("comfortable")).await?;
    pick_density(a, "compact").await?;
    if kept {
        Ok(())
    } else {
        Err("the density picked for the gallery table went back to compact when the page opened again".into())
    }
}

/// Every press, in turn.
pub(super) async fn presses(a: &Admin) -> Result<(), String> {
    copy(a).await?;
    copy_icon(a).await?;
    close_alert(a).await?;
    close_message(a).await?;
    search_from_page_two(a).await?;
    density_kept(a).await
}
