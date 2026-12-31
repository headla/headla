//! On a phone the sidebar is a menu button: it opens over the page, closes with a tap outside it, with Escape and when
//! a link is followed. The panels opened from a screen (the right panel, the Columns menu, a dialog) fit the window.

use super::audit;
use super::open;
use crate::driver::Admin;

const NAV: &str = "document.querySelector('[data-testid=app-navbar]')";

/// The menu is out of sight (and out of the tab order).
const CLOSED: &str =
    "getComputedStyle(document.querySelector('[data-testid=app-navbar]')).visibility === 'hidden'";

/// The menu is drawn inside the window.
const OPEN: &str = "(() => { const n = document.querySelector('[data-testid=app-navbar]'); const r = n.getBoundingClientRect(); \
    return getComputedStyle(n).visibility === 'visible' && r.left >= -1 && r.right <= innerWidth + 1 && r.width > 150; })()";

/// A tap on the dimmed page outside the menu.
const TAP_OUTSIDE: &str = "(document.querySelector('[data-testid=nav-scrim]').click(), true)";

async fn open_menu(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until("the menu to open", OPEN).await
}

/// The menu opens and closes in the three ways, and the button says which it is.
async fn behaviour(a: &Admin) -> Result<(), String> {
    open(a, "/admin/content/articles").await?;
    a.wait_until("the menu to start closed", CLOSED).await?;
    let (width, height, expanded): (i64, i64, String) = a
        .eval("(() => { const b = document.querySelector('[data-testid=toggle-nav]'); const r = b.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height), b.getAttribute('aria-expanded') || ''] })()")
        .await?;
    if width < 44 || height < 44 || expanded != "false" {
        return Err(format!(
            "the menu button is {width} x {height} px and expanded={expanded:?}"
        ));
    }
    open_menu(a).await?;
    let links: usize = a
        .eval(&format!(
            "{NAV}.querySelectorAll('a.nav-link, .nav-link').length"
        ))
        .await?;
    if links < 5 {
        return Err(format!("the open menu has {links} links"));
    }
    a.eval::<bool>(TAP_OUTSIDE).await?;
    a.wait_until("a tap outside to close the menu", CLOSED)
        .await?;
    open_menu(a).await?;
    a.press("Escape").await?;
    a.wait_until("Escape to close the menu", CLOSED).await?;
    open_menu(a).await?;
    crate::steps::ui::hub::go(a, "nav-users").await?;
    a.wait("[data-testid=user-row]").await?;
    a.wait_until("a followed link to close the menu", CLOSED)
        .await
}

/// The right panel is drawn inside the window.
const ASIDE_OPEN: &str = "(() => { const n = document.querySelector('[data-testid=app-aside]'); const r = n.getBoundingClientRect(); \
    return !n.hidden && r.left >= -1 && r.right <= innerWidth + 1 && r.width > 150; })()";

const ASIDE_CLOSED: &str = "document.querySelector('[data-testid=app-aside]').hidden";

/// Tap the preview button of a row to open the right panel; a tap outside it and Escape close it, and a reload does not bring it back.
async fn panel_behaviour(a: &Admin) -> Result<(), String> {
    panel_on(a, "/admin/content/articles", "[data-testid=item-row] [data-testid=row-preview]").await
}

/// The rows of the Activity list on a phone (issue 409): the action's badge is drawn on the first line, the date is whole, the columns a phone
/// does not draw are not drawn, and the preview button is a 44 px target that covers no text. Closest existing: `panel_behaviour` (the same
/// panel steps, extended to take the page and its row), and the `activity/details` step reads the panel of an entry.
const ACTIVITY_ROWS: &str = "(() => { const rows = [...document.querySelectorAll('[data-testid=activity-row]')]; if (!rows.length) return 'no rows'; \
    const shown = (el) => { const r = el.getBoundingClientRect(); return r.width > 1 && r.height > 1 && getComputedStyle(el).display !== 'none'; }; \
    const box = document.querySelector('.dt-scroll'); if (!box) return 'no scroll area'; if (box.scrollWidth > box.clientWidth + 1) return 'the list scrolls sideways by ' + (box.scrollWidth - box.clientWidth) + ' px (issue 386)'; \
    const head = document.querySelector('.dt-head-row'); if (head && shown(head)) return 'the header names one column above rows that name four things'; \
    for (const row of rows) { const badge = row.querySelector('.badge'), when = row.querySelector('.two-line > span.num'), eye = row.querySelector('[data-testid=row-preview]'); \
      if (!badge || !shown(badge) || badge.getBoundingClientRect().height > 30) return 'an action badge is not one line of its own'; \
      if (!when || when.scrollWidth > when.clientWidth + 1 || when.innerText.includes('…')) return 'a date is cut off: ' + (when && when.innerText); \
      if ([...row.querySelectorAll('.dt-hidden-on-phone')].some(shown)) return 'a column the phone does not draw is drawn'; \
      const e = eye.getBoundingClientRect(); if (e.width < 44 || e.height < 44) return 'the preview button is ' + Math.round(e.width) + ' x ' + Math.round(e.height) + ' px'; \
      if (when.getBoundingClientRect().right > e.left + 1) return 'the preview button covers the date'; \
      const rr = row.getBoundingClientRect(), above = badge.getBoundingClientRect().top - rr.top, under = rr.bottom - when.getBoundingClientRect().bottom; \
      if (above < 10 || under < 10) return 'the row has ' + Math.round(above) + ' px above its badge and ' + Math.round(under) + ' px under its lines'; } \
    return 'ok'; })()";

/// The Activity list on a phone: its rows read as the phone draws them, the details panel opens from a row and closes with its button, and the
/// list is in view again once it has closed (the panel no longer hides what the list says).
async fn activity_rows(a: &Admin) -> Result<(), String> {
    open(a, "/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let shape: String = a.eval(ACTIVITY_ROWS).await?;
    if shape != "ok" {
        return Err(shape);
    }
    const EYE: &str = "[data-testid=activity-row] [data-testid=row-preview]";
    a.click(EYE).await?;
    a.wait_until("a tapped preview button to open the panel", ASIDE_OPEN).await?;
    // The dimmed screen covers the whole window, the header included (issue 409).
    let covers: bool = a.eval("(() => { const s = document.querySelector('[data-testid=aside-scrim]'); if (!s) return false; const r = s.getBoundingClientRect(); return r.top <= 0 && r.left <= 0 && r.bottom >= innerHeight - 1 && r.right >= innerWidth - 1; })()").await?;
    if !covers {
        return Err("the dimmed screen does not cover the whole window while the panel is open".into());
    }
    // The panel is a sheet at the bottom: the title of the page is above it, in view (issue 409).
    let title_above: bool = a.eval("(() => { const t = document.querySelector('.page-head .title'); const s = document.querySelector('[data-testid=app-aside]'); return !!t && t.getBoundingClientRect().bottom <= s.getBoundingClientRect().top + 1; })()").await?;
    if !title_above {
        return Err("the details panel covers the title of the page".into());
    }
    a.click("[data-testid=aside-close]").await?;
    a.wait_until("the close button to close the panel", ASIDE_CLOSED).await?;
    a.wait_until(
        "the first row of the list to be in view again",
        "(() => { const r = document.querySelector('[data-testid=activity-row]').getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; })()",
    )
    .await?;
    panel_on(a, "/admin/activity", EYE).await
}

/// Tap the preview button of the first row of `path`; a tap outside, Escape and a reload close the panel as on the articles.
async fn panel_on(a: &Admin, path: &str, row: &str) -> Result<(), String> {
    open(a, path).await?;
    a.wait_until("the panel to start closed", ASIDE_CLOSED)
        .await?;
    a.click(row).await?;
    a.wait_until("a tapped preview button to open the panel", ASIDE_OPEN)
        .await?;
    a.eval::<bool>("(document.querySelector('[data-testid=aside-scrim]').click(), true)")
        .await?;
    a.wait_until("a tap outside to close the panel", ASIDE_CLOSED)
        .await?;
    a.click(row).await?;
    a.wait_until(
        "a tapped preview button to open the panel again",
        ASIDE_OPEN,
    )
    .await?;
    a.press("Escape").await?;
    a.wait_until("Escape to close the panel", ASIDE_CLOSED)
        .await?;
    a.click(row).await?;
    a.wait_until("the panel to open before a reload", ASIDE_OPEN)
        .await?;
    open(a, path).await?;
    a.wait_until("the panel to stay closed after a reload", ASIDE_CLOSED)
        .await
}

/// Measure the page with the menu open.
async fn menu_open(a: &Admin, found: &mut Vec<String>) {
    let seen = async {
        open(a, "/admin/content/articles").await?;
        open_menu(a).await?;
        a.settled().await
    }
    .await;
    match seen {
        Ok(()) => found.extend(audit::page(a, "the open menu", true).await),
        Err(e) => found.push(format!("the open menu: {e}")),
    }
}

/// On a phone the Columns menu is a sheet along the bottom edge, the whole width of the window, with the page dimmed, flush on the edge:
/// no border and no round corners at the bottom (issue #342).
const SHEET: &str = "(() => { if (innerWidth > 600) return 'wide'; const r = document.querySelector('[data-testid=columns-popover]').getBoundingClientRect(); \
    const dim = getComputedStyle(document.querySelector('.popover-scrim')).backgroundColor; \
    const c = getComputedStyle(document.querySelector('[data-testid=columns-popover]')); const flush = c.borderBottomLeftRadius === '0px' && c.borderBottomRightRadius === '0px' && c.borderBottomWidth === '0px'; \
    return [Math.abs(r.left) <= 1, Math.abs(r.right - innerWidth) <= 1, Math.abs(r.bottom - innerHeight) <= 1, dim !== 'rgba(0, 0, 0, 0)', flush].every(Boolean) ? 'sheet' : `${r.left}|${r.right}|${r.bottom}|${dim}|flush ${flush}`; })()";

/// A panel, menu or dialog opened from a page, measured and closed again by reloading.
async fn panel(
    a: &Admin,
    (path, trigger, shown, name): (&str, &str, &str, &str),
    found: &mut Vec<String>,
) {
    let seen = async {
        open(a, path).await?;
        a.click(trigger).await?;
        a.wait(shown).await?;
        a.settled().await
    }
    .await;
    match seen {
        Ok(()) => {
            found.extend(audit::page(a, &format!("{path} with {name} open"), true).await);
            if shown == "[data-testid=columns-popover]" {
                match a.eval::<String>(SHEET).await {
                    Ok(s) if s == "sheet" || s == "wide" => {}
                    Ok(s) => found.push(format!("{path}: the Columns menu is not a sheet along the bottom ({s})")),
                    Err(e) => found.push(format!("{path} with {name} open: {e}")),
                }
            }
            match a.axe().await {
                Ok(list) => found.extend(
                    list.iter()
                        .map(|v| format!("{path} with {name} open: {}", v.describe())),
                ),
                Err(e) => found.push(format!("{path} with {name} open: {e}")),
            }
        }
        Err(e) => found.push(format!("{path} with {name} open: {e}")),
    }
}

/// The menu, the right panel, the Columns menu, the page menu and a dialog, on a phone.
pub(super) async fn menu_and_panels(a: &Admin, found: &mut Vec<String>) {
    if let Err(e) = behaviour(a).await {
        found.push(format!("the menu: {e}"));
    }
    if let Err(e) = panel_behaviour(a).await {
        found.push(format!("the right panel: {e}"));
    }
    if let Err(e) = activity_rows(a).await {
        found.push(format!("the Activity list on a phone: {e}"));
    }
    menu_open(a, found).await;
    let panels = [
        (
            "/admin/content/articles",
            "[data-testid=item-row] [data-testid=row-preview]",
            "[data-testid=aside-selection]",
            "the right panel",
        ),
        (
            "/admin/content/articles",
            "[data-testid=filter-toggle]",
            "[data-testid=filter-field]",
            "the filter fields",
        ),
        (
            "/admin/content/articles/1",
            "[data-testid=field-published_on-date-open]",
            "[data-testid=field-published_on-date-calendar]",
            "the date calendar",
        ),
        (
            "/admin/content/articles",
            "[data-testid=columns-menu]",
            "[data-testid=columns-popover]",
            "the Columns panel",
        ),
        (
            "/admin/model/articles",
            "[data-testid=page-menu]",
            "[data-testid=page-menu-list]",
            "the page menu",
        ),
        (
            "/admin/tokens",
            "[data-testid=new-token]",
            "[data-testid=token-modal]",
            "the new token dialog",
        ),
        (
            "/admin/model/articles",
            "[data-testid=new-field]",
            "[data-testid=field-modal]",
            "the add field dialog",
        ),
    ];
    for p in panels {
        panel(a, p, found).await;
    }
}
