//! The "Reset width" line of the heading menu (issue #1321): a column a person widened (or that a pin left a width on) goes back to the
//! width its content needs, pinned or not, from the menu and so without the edge's Home key (which a phone does not draw). Part of the
//! `table` step.
//!
//! Closest existing check: `uses` in `head_menu.rs`, which pins and unpins from the same menu; that file is at the size limit.

use super::datatable::{close_menu, open_menu as columns_menu, width_of};
use crate::driver::Admin;

const MENU: &str = "[data-testid=head-menu]";

/// Run the line `id` of the heading menu of Title and wait for the menu to close.
async fn pick(a: &Admin, id: &str) -> Result<(), String> {
    a.click("[data-testid=head-menu-btn-title]").await?;
    a.wait(MENU).await?;
    a.click(&format!("[data-testid=head-{id}]")).await?;
    a.wait_until(&format!("the heading menu to close after {id}"), &format!("!document.querySelector({MENU:?})")).await?;
    a.settled().await
}

/// Is the Reset width line of Title's menu disabled? The menu is closed again.
async fn disabled(a: &Admin) -> Result<bool, String> {
    a.click("[data-testid=head-menu-btn-title]").await?;
    a.wait(MENU).await?;
    let off: bool = a.eval("document.querySelector('[data-testid=head-reset-width]')?.disabled ?? null").await?;
    // A click outside closes it, as the heading menu's own step does after a picture.
    a.eval::<bool>("(document.querySelector('.popover-scrim:has(+ [data-testid=head-menu])')?.click(), true)").await?;
    a.wait_until("the heading menu to close after a click outside", &format!("!document.querySelector({MENU:?})")).await?;
    Ok(off)
}

/// Wait until Title is `want` px wide (within 2 px).
async fn title_is(a: &Admin, what: &str, want: f64) -> Result<(), String> {
    let js = format!("Math.abs(({}) - {want}) <= 2", width_of("title"));
    if a.wait_until(&format!("Title to be {want:.0}px wide {what}"), &js).await.is_err() {
        let now: f64 = a.eval(&width_of("title")).await?;
        return Err(format!("reset width: Title is {now:.0}px wide {what}, not {want:.0}px"));
    }
    Ok(())
}

async fn lines(a: &Admin, own: f64) -> Result<(), String> {
    if !disabled(a).await? {
        return Err("reset width: a column nobody sized offers to reset its width".into());
    }
    pick(a, "wider").await?;
    title_is(a, "after Make wider", own + 32.0).await?;
    if disabled(a).await? {
        return Err("reset width: a widened column cannot reset its width".into());
    }
    pick(a, "reset-width").await?;
    title_is(a, "after Reset width", own).await?;
    // Pinned, the column keeps a fixed width: the reset fits it to its content, as a double click on its edge does.
    pick(a, "pin").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=resize-title]')?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true })), true)").await?;
    a.settled().await?;
    let fitted: f64 = a.eval(&width_of("title")).await?;
    pick(a, "wider").await?;
    title_is(a, "pinned and widened", fitted + 32.0).await?;
    pick(a, "reset-width").await?;
    title_is(a, "pinned, after Reset width", fitted).await?;
    // Unpinned, it keeps the width it had; the line takes it back to the width the rows give an unsized column.
    pick(a, "pin").await?;
    title_is(a, "unpinned", fitted).await?;
    if disabled(a).await? {
        return Err("reset width: a column that kept its width in a pin cannot reset it".into());
    }
    pick(a, "reset-width").await?;
    title_is(a, "unpinned, after Reset width", own).await?;
    if !disabled(a).await? {
        return Err("reset width: the line stays on after the width was reset".into());
    }
    Ok(())
}

pub(super) async fn reset_width(a: &Admin) -> Result<String, String> {
    a.resize(1280, 800).await?;
    a.settled().await?;
    let own: f64 = a.eval(&width_of("title")).await?;
    let done = lines(a, own).await;
    // The fault of the check comes first: a clean-up that fails too must not hide it.
    let left = async {
        a.press("Escape").await?;
        columns_menu(a).await?;
        a.click("[data-testid=columns-reset]").await?;
        close_menu(a).await
    }
    .await;
    done?;
    left?;
    Ok("Reset width in the heading menu takes a widened column, pinned or not, back to its content's width".into())
}
