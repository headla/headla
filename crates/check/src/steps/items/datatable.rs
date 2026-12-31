//! The shared data table, used like a person would: sort a column, drag its
//! edge to resize, pin and hide columns, select rows, and find the settings
//! kept after a refresh.

use super::{table_cue, table_grid, table_pins, table_reset, table_resize};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("table", 80)];

/// The numbers of the Views column, top to bottom.
const VIEWS: &str = "(() => { const heads = [...document.querySelectorAll('.dt-head-row .dt-cell')]; \
    const i = heads.findIndex(h => h.dataset.testid === 'th-views'); \
    return [...document.querySelectorAll('[data-testid=item-row]')].map(r => parseFloat(r.children[i].innerText.replace(/,/g, ''))); })()";

/// A mouse event on an element, as the browser would send it.
pub(super) fn mouse(selector: &str, kind: &str, x: i64) -> String {
    format!(
        "(() => {{ const el = document.querySelector({selector:?}); if (!el) return false; \
         el.dispatchEvent(new MouseEvent({kind:?}, {{ bubbles: true, cancelable: true, clientX: {x}, clientY: 100 }})); return true; }})()"
    )
}

pub(super) fn width_of(key: &str) -> String {
    format!("document.querySelector('[data-testid=th-{key}]')?.getBoundingClientRect().width ?? 0")
}

/// What is under the centre of the Views sort button, and its header's `aria-sort` (why a click did not sort).
pub(super) const SORT_DIAG: &str = "(() => { const b = document.querySelector('[data-testid=sort-views]'); if (!b) return 'no sort button'; \
    const r = b.getBoundingClientRect(); const el = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
    return 'button at ' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) + '; hit ' + \
    (el ? (el.className + ' ' + (el.dataset.testid || '')) : 'nothing') + '; aria-sort ' + \
    document.querySelector('[data-testid=th-views]')?.getAttribute('aria-sort') + '; card ' + \
    document.querySelector('[data-testid=table-card]').clientWidth + ', scroll ' + document.querySelector('.dt-scroll').scrollWidth + '/' + \
    document.querySelector('.dt-scroll').clientWidth + '; header ' + [...document.querySelectorAll('.dt-head-row .dt-cell')] \
    .map(c => (c.dataset.testid || c.className) + ' ' + Math.round(c.getBoundingClientRect().width) + '@' + Math.round(c.getBoundingClientRect().x)).join(', '); })()";

fn sort_state(key: &str) -> String {
    format!("(document.querySelector('[data-testid=th-{key}]')?.getAttribute('aria-sort') || '')")
}

/// Is the header's arrow at full strength (`true`) or hidden (`false`)?
fn arrow_shown(key: &str, shown: bool) -> String {
    format!(
        "(() => {{ const el = document.querySelector('[data-testid=arrow-{key}]'); \
        return !!el && (getComputedStyle(el).opacity === '1') === {shown}; }})()"
    )
}

fn is_ordered(v: &[f64], descending: bool) -> bool {
    v.len() > 1
        && v.windows(2).all(|w| {
            if descending {
                w[0] >= w[1]
            } else {
                w[0] <= w[1]
            }
        })
}

/// Click the Views header: ascending, descending, then unsorted. The rows come
/// back from the API in that order.
async fn sorting(a: &Admin) -> Result<String, String> {
    let hidden: bool = a.eval(&arrow_shown("views", false)).await?;
    if !hidden {
        return Err("an unsorted column shows its arrow before it is hovered".into());
    }
    a.click("[data-testid=sort-views]").await?;
    if let Err(e) = a
        .wait_until(
            "ascending sort",
            &format!("{} === 'ascending'", sort_state("views")),
        )
        .await
    {
        let diag: String = a.eval(SORT_DIAG).await.unwrap_or_default();
        return Err(format!("{e}; {diag}"));
    }
    a.wait_until("rows sorted up", &format!("(() => {{ const v = {VIEWS}; return v.length > 1 && v.every((x, i) => i === 0 || v[i - 1] <= x); }})()")).await?;
    a.wait_until("the sorted column's arrow", &arrow_shown("views", true))
        .await?;
    let up: Vec<f64> = a.eval(VIEWS).await?;
    a.click("[data-testid=sort-views]").await?;
    a.wait_until("rows sorted down", &format!("(() => {{ const v = {VIEWS}; return {} === 'descending' && v.every((x, i) => i === 0 || v[i - 1] >= x); }})()", sort_state("views"))).await?;
    let down: Vec<f64> = a.eval(VIEWS).await?;
    a.click("[data-testid=sort-views]").await?;
    a.wait_until("sort off", &format!("{} === 'none'", sort_state("views")))
        .await?;
    if !is_ordered(&up, false) || !is_ordered(&down, true) {
        return Err(format!(
            "sorted rows are not in order: up {up:?}, down {down:?}"
        ));
    }
    Ok(format!("Views sorted up {up:?}, down {down:?}, then off"))
}

pub(super) async fn open_menu(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=columns-menu]").await?;
    a.wait("[data-testid=columns-popover]").await
}

pub(super) async fn close_menu(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)")
        .await?;
    a.wait_until(
        "the menu to close",
        "!document.querySelector('[data-testid=columns-popover]')",
    )
    .await
}

/// Issue #342: the Columns button shows it is open, and the pin of a pinned column differs from the pin of one that is not.
const MENU_STATE: &str = "(() => { const bg = s => getComputedStyle(document.querySelector(s)).backgroundColor; \
    const b = document.querySelector('[data-testid=columns-menu]'); const on = bg('[data-testid=col-pin-title]'), off = bg('[data-testid=col-pin-slug]'); \
    return [b.getAttribute('aria-expanded') === 'true' && bg('[data-testid=columns-menu]') === on, document.querySelector('[data-testid=col-pin-title]').getAttribute('aria-pressed') === 'true' && on !== off, \
      document.querySelector('[data-testid=col-pin-slug]').getAttribute('aria-pressed') === 'false'].join('|'); })()";

/// Pin Title, hide Slug; both survive a refresh. A pinned column keeps its width on the next page.
async fn pinning_and_hiding(a: &Admin, t: &Target) -> Result<String, String> {
    open_menu(a).await?;
    a.click("[data-testid=col-pin-title]").await?;
    a.wait_until(
        "Title pinned",
        "document.querySelector('[data-testid=th-title]')?.classList.contains('pinned') === true",
    )
    .await?;
    // Read once the colours have settled (a button fades its background in).
    let settled = a.wait_until("the open and pinned looks", &format!("{MENU_STATE} === 'true|true|true'")).await;
    let state: String = a.eval(MENU_STATE).await?;
    if settled.is_err() || state != "true|true|true" {
        return Err(format!("the open Columns button or the pin of a pinned column looks like the others: {state} (open, pinned pin, plain pin)"));
    }
    a.click("[data-testid=col-toggle-slug]").await?;
    a.wait_until(
        "Slug hidden",
        "!document.querySelector('[data-testid=th-slug]')",
    )
    .await?;
    close_menu(a).await?;
    a.reload().await?;
    a.wait("[data-testid=item-row]").await?;
    a.wait_until(
        "the saved columns after a refresh",
        "document.querySelector('[data-testid=th-title]')?.classList.contains('pinned') === true && !document.querySelector('[data-testid=th-slug]')",
    )
    .await?;
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    a.wait_until("columns reset", "!!document.querySelector('[data-testid=th-slug]') && !document.querySelector('[data-testid=th-title]')?.classList.contains('pinned')").await?;
    close_menu(a).await?;
    // Reset gives the first layout again: every column as wide as its content, no wider (issue #248).
    if a.wait_until("the columns fitted again", &format!("{} === ''", table_resize::LOOSE_COLUMNS)).await.is_err() {
        let loose: String = a.eval(table_resize::LOOSE_COLUMNS).await?;
        return Err(format!("after Reset columns are wider than their content: {loose}"));
    }
    let kept = table_pins::pinned_width_stays(a, t).await?;
    Ok(format!("Title pinned and Slug hidden from the Columns menu, both kept after a refresh, then reset to widths that fit the content; {kept}"))
}

/// Tick the header box: every row is selected and the bulk bar appears.
async fn selecting(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=select-all]").await?;
    a.wait("[data-testid=bulk-bar]").await?;
    let count = a.text("[data-testid=bulk-count]").await?;
    a.click("[data-testid=bulk-clear]").await?;
    a.wait_until(
        "the selection to clear",
        "!document.querySelector('[data-testid=bulk-bar]')",
    )
    .await?;
    Ok(format!("select-all showed \"{count}\", then cleared"))
}

/// The last column, scrolled to: the table scrolls inside itself, the pinned
/// column stays at the left, and the page does not scroll sideways.
const SCROLLED: &str = "(() => { const box = document.querySelector('.dt-scroll'); box.scrollLeft = box.scrollWidth; \
    const b = box.getBoundingClientRect(); \
    const heads = document.querySelectorAll('[data-testid^=th-]'); const last = heads[heads.length - 1].getBoundingClientRect(); \
    const pin = document.querySelector('[data-testid=th-title]').getBoundingClientRect(); \
    const main = document.querySelector('main'); \
    return [box.scrollLeft > 0, last.right <= b.right + 1 && last.left >= b.left, pin.left <= b.left + 60 + 44 && pin.right > b.left, \
        document.documentElement.scrollWidth <= innerWidth + 1 && main.scrollWidth <= main.clientWidth + 1].join('|'); })()";

/// Pin Title, make it very wide, and scroll the last column into view.
async fn scrolling(a: &Admin) -> Result<String, String> {
    open_menu(a).await?;
    a.click("[data-testid=col-pin-title]").await?;
    close_menu(a).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-title]", "mousedown", 300))
        .await?;
    a.wait("[data-testid=resize-overlay]").await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mousemove", 1100))
        .await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mouseup", 1100))
        .await?;
    a.wait_until(
        "the table to scroll sideways",
        "(() => { const b = document.querySelector('.dt-scroll'); return b.scrollWidth > b.clientWidth + 100; })()",
    )
    .await?;
    let state: String = a.eval(SCROLLED).await?;
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await?;
    if state != "true|true|true|true" {
        return Err(format!(
            "scrolled table: scrolled, last column in view, pinned column kept, page not sideways = {state}"
        ));
    }
    Ok("a very wide pinned Title made the table scroll inside itself: Featured scrolled into view, Title stayed at the left, the page did not scroll sideways".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    a.click("[data-testid=nav-articles]").await?;
    a.wait("[data-testid=item-row]").await?;
    let sort = sorting(a).await?;
    let resize = table_resize::resizing(a).await?;
    let pin = pinning_and_hiding(a, t).await?;
    let scroll = scrolling(a).await?;
    let grid = table_grid::one_grid(a).await?;
    let cue = table_cue::edge_cue(a).await?;
    let reset = table_reset::reset_width(a).await?;
    let select = selecting(a).await?;
    table_resize::pictures(a).await?;
    let card = table_cue::activity_card(a).await?;
    Ok(format!("{sort}; {resize}; {pin}; {scroll}; {grid}; {cue}; {reset}; {select}; {card}; the list at 1440 and 390 px in shots/review-248"))
}

pub(crate) async fn data_table(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("table", true, d),
        Err(e) => r.record("table", false, format!("{e} (at {})", a.path().await)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_means_every_neighbour_is_in_order() {
        assert!(is_ordered(&[1.0, 2.0, 2.0], false));
        assert!(is_ordered(&[3.0, 2.0, 2.0], true));
        assert!(!is_ordered(&[2.0, 1.0], false));
        assert!(!is_ordered(&[5.0], false), "one row proves nothing");
    }
}
