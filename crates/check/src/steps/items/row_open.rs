//! Clicking a row of a table opens the item straight away (issue #252): a click, and Enter on a focused row, land on the item page with the
//! right panel closed; the row is a real link (its address is the page of the item, so Ctrl/Cmd-click and a middle click open a new tab);
//! Space on a focused row and the preview button at its end open the quick look in the right panel; the checkbox selects and never opens.

use crate::driver::Admin;
use crate::report::Report;

crate::steps::auto_step!("row-open", 398, |c, r| {
    if let Some(admin) = c.admin {
        row_open(admin, r).await;
    }
});

const LIST: &str = "/admin/content/articles";
const ROW: &str = "[data-testid=item-row]";
const PANEL_OPEN: &str =
    "document.querySelector('[data-testid=app-shell]').classList.contains('aside-open')";
const ON_ITEM: &str = "/^\\/admin\\/content\\/articles\\/\\d+$/.test(location.pathname)";

async fn list(a: &Admin) -> Result<(), String> {
    a.goto(LIST).await?;
    a.wait_until(
        "the rows of the articles",
        &format!("document.querySelectorAll({ROW:?}).length >= 6"),
    )
    .await?;
    a.wait("[data-testid=row-preview]").await
}

async fn path(a: &Admin) -> Result<String, String> {
    a.eval("location.pathname").await
}

/// The row is a link to the page of its item, whatever is in the other cells.
async fn is_a_link(a: &Admin) -> Result<String, String> {
    list(a).await?;
    let (id, href): (String, String) = a
        .eval::<Vec<String>>(&format!("(() => {{ const r = document.querySelector({ROW:?}); return [r.dataset.id, r.querySelector('[data-testid=row-link]')?.getAttribute('href') ?? '']; }})()"))
        .await
        .map(|v| (v[0].clone(), v[1].clone()))?;
    if href != format!("{LIST}/{id}") {
        return Err(format!("the row of item {id} links to {href:?}"));
    }
    let hidden: bool = a
        .eval(&format!("document.querySelector({ROW:?} + ' [data-testid=row-link]').getAttribute('aria-hidden') === 'true' && document.querySelector({ROW:?} + ' [data-testid=row-link]').tabIndex === -1"))
        .await?;
    if !hidden {
        return Err("the link of a row is a stop of Tab or is read out".into());
    }
    Ok(format!(
        "a row is a link to {href} (Ctrl/Cmd-click and a middle click open it in a new tab)"
    ))
}

/// A click anywhere on the row lands on the item page, and a panel that was open is closed by it.
async fn click_opens(a: &Admin) -> Result<String, String> {
    list(a).await?;
    a.click("[data-testid=row-preview]").await?;
    a.wait_until("the panel", PANEL_OPEN).await?;
    if path(a).await? != LIST {
        return Err("the preview button left the list".into());
    }
    a.click(&format!("{ROW} .dt-cell:nth-child(3)")).await?;
    a.wait_until("the item page", ON_ITEM).await?;
    a.wait("[data-testid=field-title]").await?;
    if a.eval::<bool>(PANEL_OPEN).await? {
        return Err("the right panel stayed open on the item page".into());
    }
    list(a).await?;
    a.click(&format!("{ROW} .dt-cell:nth-child(2)")).await?;
    a.wait_until("the item page from the first cell", ON_ITEM)
        .await?;
    Ok("a click on a row opens its item page (from the first cell and from another cell) and closes the panel".into())
}

/// The keyboard is on the rows of the list.
const ON_GRID: &str = "document.activeElement?.getAttribute('role') === 'grid'";
/// The keyboard is in the right panel.
const IN_PANEL: &str = "!!document.activeElement?.closest('[data-testid=app-aside]')";

/// Space opens the quick look, which takes the keyboard, and stays on the list. The keyboard moves into the panel a moment after it
/// opens (issue #553: an Enter pressed in that moment opened the item, one pressed after it did nothing), so the step waits for that
/// move before it goes on.
async fn space(a: &Admin) -> Result<(), String> {
    list(a).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=items-table]').focus(), true)")
        .await?;
    a.press("ArrowDown").await?;
    a.wait_until("the first row to be active", "!!document.querySelector('[data-testid=items-table]').getAttribute('aria-activedescendant')").await?;
    a.press("Space").await?;
    a.wait_until("the quick look", PANEL_OPEN).await?;
    a.wait_until("the keyboard in the quick look", IN_PANEL).await?;
    if path(a).await? != LIST {
        return Err("Space left the list".into());
    }
    let ticked: usize = a.count(&format!("{ROW}[aria-selected=true]")).await;
    if ticked != 0 {
        return Err(format!("Space selected {ticked} rows"));
    }
    Ok(())
}

/// Enter opens the item; Space opens the quick look and stays on the list. With the keyboard back on the rows (Escape) and the panel
/// open again (`]`), Enter on the active row opens its page and closes the panel.
async fn keys(a: &Admin) -> Result<String, String> {
    space(a).await?;
    a.press("Escape").await?;
    a.wait_until("the keyboard back on the rows", ON_GRID).await?;
    a.wait_until("the quick look to close", &format!("!({PANEL_OPEN})")).await?;
    a.press("]").await?;
    a.wait_until("the panel", PANEL_OPEN).await?;
    if !a.eval::<bool>(ON_GRID).await? {
        return Err("] moved the keyboard off the rows".into());
    }
    a.press("Enter").await?;
    a.wait_until("the item page", ON_ITEM).await?;
    if a.eval::<bool>(PANEL_OPEN).await? {
        return Err("the right panel stayed open after Enter".into());
    }
    Ok("Space on a focused row opens the quick look, which takes the keyboard, and selects nothing; Enter opens the item page and closes the panel".into())
}

/// The checkbox selects the row and does not open it.
async fn checkbox(a: &Admin) -> Result<String, String> {
    list(a).await?;
    a.click(&format!("{ROW} [data-testid=select-row]")).await?;
    a.wait_until("the row to be selected", &format!("document.querySelector({ROW:?} + ' [data-testid=select-row]').getAttribute('aria-checked') === 'true'")).await?;
    a.frames(10).await?;
    if path(a).await? != LIST {
        return Err("ticking a row opened it".into());
    }
    Ok("the checkbox selects the row and the list stays".into())
}

async fn run(a: &Admin) -> Result<String, String> {
    let one = is_a_link(a).await?;
    let two = click_opens(a).await?;
    let three = keys(a).await?;
    let four = checkbox(a).await?;
    Ok(format!("{one}; {two}; {three}; {four}"))
}

pub(crate) async fn row_open(a: &Admin, r: &mut Report) {
    match run(a).await {
        Ok(d) => r.record("row-open", true, d),
        Err(e) => r.record("row-open", false, format!("{e} (at {})", a.path().await)),
    }
}
