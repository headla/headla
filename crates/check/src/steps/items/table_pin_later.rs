//! A pinned column that had no width to keep when it was pinned (issue #1213): a layout saved before pins stored a width, a column pinned
//! while it was hidden, and one pinned from a phone's card. Each is measured once its heading is drawn and keeps that width, never the
//! bare minimum. And the active card of a phone keeps its accent edge when its first column is pinned. Part of the `table` step.
//!
//! Closest existing check: `pin_and_turn` in `table_pins.rs`. It pins headings that are drawn, on a list that keeps other settings on a
//! phone and starts its cards with a checkbox; the webhooks have one layout for every window and no checkbox.

use super::datatable::{close_menu, open_menu};
use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

const HOOKS: &str = "/admin/webhooks";

/// The widths of the Name and the Address column.
const WIDTHS: &str = "(() => ['name', 'url'].map(k => document.querySelector(`[data-testid=th-${k}]`).getBoundingClientRect().width))()";

/// Name and Address pinned as a layout saved before issue #1213 has them: without a width. False when the list saved no layout.
const SAVE_OLD_PINS: &str = "(() => { const key = Object.keys(localStorage).find(k => k.includes('.table.webhooks.')); if (!key) return false; \
    const saved = JSON.parse(localStorage.getItem(key)); saved.layout.columns.forEach(c => { if (['name', 'url'].includes(c.key)) { c.pinned = true; delete c.width; } }); \
    localStorage.setItem(key, JSON.stringify(saved)); return true; })()";

/// The widths saved for Name and Address, 0 for none.
const SAVED: &str = "(() => { const key = Object.keys(localStorage).find(k => k.includes('.table.webhooks.')); const cols = JSON.parse(localStorage.getItem(key)).layout.columns; \
    return ['name', 'url'].map(k => cols.find(c => c.key === k).width || 0); })()";

/// What is wrong with the first card of a phone, which is active and has its first column pinned: no accent edge on its first cell, or an
/// edge on another one. Empty when all is well.
const ACTIVE_FAULTS: &str = "(() => { const row = document.querySelector('.dt-body-row.active'); if (!row) return 'no active card'; \
    const cells = [...row.querySelectorAll(':scope > .dt-cell')], edge = c => getComputedStyle(c).boxShadow; \
    if (!cells[0].classList.contains('pinned')) return 'its first column is not pinned'; \
    if (!edge(cells[0]).includes('inset')) return `the active card has no accent edge: ${edge(cells[0])}`; \
    return cells.slice(1).filter(c => edge(c) !== 'none').map(c => `${c.dataset.label} has an edge`).join('; '); })()";

/// Both widths once the list stands still.
async fn widths(a: &Admin) -> Result<(f64, f64), String> {
    a.wait("[data-testid=webhook-row]").await?;
    a.settled().await?;
    a.eval(WIDTHS).await
}

/// How far a width may be off. The line of a pinned column is 1 px of its need, and the growing columns share the room by tenths of their
/// needs, so that pixel can move 3 px of room between the two. Their minimums are 26 and 108 px less than their widths.
const ROOM: f64 = 5.0;

/// Are both columns about as wide as they were?
fn kept(when: &str, was: (f64, f64), now: (f64, f64)) -> Result<(), String> {
    if (now.0 - was.0).abs() > ROOM || (now.1 - was.1).abs() > ROOM {
        return Err(format!("{when}, Name and Address are {:.0} and {:.0}px wide, not {:.0} and {:.0}px", now.0, now.1, was.0, was.1));
    }
    Ok(())
}

/// Give the list its first layout again.
async fn reset(a: &Admin) -> Result<(), String> {
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await
}

/// Click the pin of `key` in the open Columns menu.
async fn pin(a: &Admin, key: &str) -> Result<(), String> {
    let button = format!("[data-testid=col-pin-{key}]");
    a.click(&button).await?;
    let pressed = format!("document.querySelector('{button}')?.getAttribute('aria-pressed') === 'true'");
    a.wait_until(&format!("{key} pinned"), &pressed).await
}

async fn saved_without_a_width(a: &Admin, was: (f64, f64)) -> Result<(), String> {
    if !a.eval::<bool>(SAVE_OLD_PINS).await? {
        return Err("the webhooks saved no layout".into());
    }
    a.goto(HOOKS).await?;
    kept("with pins saved without a width", was, widths(a).await?)?;
    kept("in the layout saved then", was, a.eval(SAVED).await?)
}

async fn pinned_while_hidden(a: &Admin, was: (f64, f64)) -> Result<(), String> {
    reset(a).await?;
    open_menu(a).await?;
    a.click("[data-testid=col-toggle-url]").await?;
    a.wait_until("Address hidden", "!document.querySelector('[data-testid=th-url]')").await?;
    pin(a, "url").await?;
    a.click("[data-testid=col-toggle-url]").await?;
    a.wait("[data-testid=th-url]").await?;
    close_menu(a).await?;
    kept("with Address pinned while hidden", was, widths(a).await?)?;
    let (_, saved): (f64, f64) = a.eval(SAVED).await?;
    kept("in the layout saved then", was, (was.0, saved))
}

async fn pinned_on_a_phone(a: &Admin, was: (f64, f64)) -> Result<(), String> {
    reset(a).await?;
    a.resize(390, 844).await?;
    open_menu(a).await?;
    pin(a, "name").await?;
    close_menu(a).await?;
    a.eval::<bool>("(document.querySelector('.dt-grid').focus(), true)").await?;
    a.press("ArrowDown").await?;
    a.wait(".dt-body-row.active").await?;
    a.settled().await?;
    a.screenshot(std::path::Path::new("shots/review-1213/pinned-active-card-390.png")).await?;
    let card: String = a.eval(ACTIVE_FAULTS).await?;
    if !card.is_empty() {
        return Err(format!("a phone card with Name pinned: {card}"));
    }
    a.resize(1280, 800).await?;
    kept("with Name pinned from its phone card", was, widths(a).await?)
}

/// The three ways to pin a column that has no width yet, on a list of one webhook whose name and address are longer than their minimums.
async fn three_ways(a: &Admin) -> Result<String, String> {
    std::fs::create_dir_all("shots/review-1213").map_err(|e| e.to_string())?;
    a.resize(1280, 800).await?;
    a.goto(HOOKS).await?;
    let was = widths(a).await?;
    saved_without_a_width(a, was).await?;
    a.screenshot(std::path::Path::new("shots/review-1213/pinned-before-1280.png")).await?;
    pinned_while_hidden(a, was).await?;
    pinned_on_a_phone(a, was).await?;
    Ok(format!("pinned without a width (saved before, while hidden, from a phone card) Name and Address kept {:.0} and {:.0}px, and the active phone card kept its edge", was.0, was.1))
}

/// Run the checks on a webhook made for them; the list has its first layout and no webhook afterwards.
pub(super) async fn measured_later(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let hook = json!({"name": "Tell the newsletter service", "events": ["created"], "enabled": false,
        "url": "http://127.0.0.1:9/hooks/newsletter/subscribers"});
    let made = t.data(&token, "POST", "/webhooks", hook).await;
    let id = made["id"].as_str().ok_or_else(|| format!("the webhook was not made: {made}"))?;
    let done = three_ways(a).await;
    let first_layout = async {
        a.resize(1280, 800).await?;
        reset(a).await
    }
    .await;
    t.send(Some(&token), "DELETE", &format!("/webhooks/{id}"), Value::Null).await;
    // The fault of the check comes first: a clean-up that fails too must not hide it.
    let said = done?;
    first_layout.map(|()| said)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test, `a_column_that_moved_by_more_than_half_a_pixel_is_a_fault` in `table_pins.rs`, checks the place of a second column.
    #[test]
    fn a_column_at_its_minimum_is_a_fault_and_a_shifted_share_is_not() {
        assert!(kept("x", (213.0, 300.0), (208.0, 305.0)).is_ok());
        assert!(kept("x", (213.0, 300.0), (207.0, 300.0)).is_err(), "Name");
        assert!(kept("x", (213.0, 300.0), (213.0, 294.0)).is_err(), "Address");
    }
}
