//! The column edge of the shared data table, used like a person would: drag it, reload and find the width kept, press the arrow keys
//! and Enter on the focused edge, double-click it, Wider and Narrower in the Columns menu by keyboard, and see the list at a wide
//! window and at a phone width (issue #248). Part of the `table` step.

use super::datatable::{close_menu, mouse, open_menu, width_of};
use super::table_menu_theme::{fields_pictures, menu_themes, restore_theme, theme_now};
use super::table_look::{phone_faults, wide_faults, MENU_FAULTS, MENU_LOOK_FAULTS};
use crate::driver::steady::STEADY_LIMIT;
use crate::driver::Admin;

/// Press on a header's edge, move the mouse, let go.
pub(super) async fn resizing(a: &Admin) -> Result<String, String> {
    let loose: String = a.eval(LOOSE_COLUMNS).await?;
    if !loose.is_empty() {
        return Err(format!("the first layout left columns wider than their content: {loose}"));
    }
    let before: f64 = a.eval(&width_of("title")).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-title]", "mousedown", 300))
        .await?;
    a.wait("[data-testid=resize-overlay]").await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mousemove", 380))
        .await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mouseup", 380))
        .await?;
    a.wait_until(
        "the drag to end",
        "!document.querySelector('[data-testid=resize-overlay]')",
    )
    .await?;
    let after: f64 = a.eval(&width_of("title")).await?;
    if after - before < 60.0 {
        return Err(format!(
            "Title column went from {before:.0}px to {after:.0}px after dragging 80px"
        ));
    }
    let kept = reload_width(a, "title", after).await?;
    let keys = keyboard_resize(a).await?;
    let fitted = fit_on_enter(a, after).await?;
    let saved = reload_width(a, "title", fitted).await?;
    let menu = menu_resize(a, saved).await?;
    Ok(format!(
        "Title column dragged from {before:.0}px to {after:.0}px, kept {kept:.0}px after a refresh; {keys}; Enter fits the content at {fitted:.0}px, kept {saved:.0}px after a refresh; {menu}"
    ))
}

/// Wider and Narrower in the Columns menu, pressed with Enter on the focused button, move the Title column by 32 px each; the width
/// is kept after a refresh. Extends the keyboard check above, from the menu instead of the edge.
async fn menu_resize(a: &Admin, start: f64) -> Result<String, String> {
    open_menu(a).await?;
    for (button, presses, want) in [("col-wider-title", 2, start + 64.0), ("col-narrower-title", 1, start + 32.0)] {
        a.eval::<bool>(&format!("(document.querySelector('[data-testid={button}]')?.focus(), true)")).await?;
        for _ in 0..presses {
            a.press("Enter").await?;
        }
        let at = format!("Math.abs(({}) - {want}) < 1", width_of("title"));
        if a.wait_until("the Title column at its new width", &at).await.is_err() {
            let got: f64 = a.eval(&width_of("title")).await?;
            return Err(format!("{button} pressed {presses} times left Title at {got:.0}px, not {want:.0}px"));
        }
    }
    close_menu(a).await?;
    let kept = reload_width(a, "title", start + 32.0).await?;
    Ok(format!("Wider twice and Narrower once from the Columns menu took Title from {start:.0}px to {kept:.0}px, kept after a refresh"))
}

/// The columns of the first layout that are wider than both their minimum and what their widest cell (header included) needs:
/// `key width>need`, or empty. The last column takes the rest of the row (the review of issue #248: no empty track before the row's
/// buttons), so it is not one of them; `table_look::wide_faults` checks that it ends where the row ends.
pub(super) const LOOSE_COLUMNS: &str = "(() => { const heads = [...document.querySelectorAll('.dt-head-row > .dt-cell')]; \
    const rest = heads.filter(h => h.dataset.testid?.startsWith('th-')).pop(); \
    const rows = [...document.querySelectorAll('[data-testid=item-row]')]; \
    const natural = el => { const w = el.style.width; el.style.width = 'max-content'; const n = el.getBoundingClientRect().width; el.style.width = w; return n; }; \
    return heads.map((h, i) => { const key = (h.dataset.testid || '').replace(/^th-/, ''); if (!h.dataset.testid?.startsWith('th-') || h === rest) return ''; \
    const need = Math.max(natural(h), ...rows.map(r => r.children[i] ? natural(r.children[i]) : 0)); const has = h.getBoundingClientRect().width; \
    const min = +(h.dataset.min || 0); \
    return has > Math.max(need, min) + 2 ? key + ' ' + Math.round(has) + '>' + Math.round(need) : ''; }).filter(Boolean).join(', '); })()";

/// Reload the list and check that the column is still `want` pixels wide (a dragged or fitted width is remembered).
async fn reload_width(a: &Admin, key: &str, want: f64) -> Result<f64, String> {
    a.reload().await?;
    a.wait("[data-testid=item-row]").await?;
    let got: f64 = a.eval(&width_of(key)).await?;
    if (got - want).abs() > 1.0 {
        return Err(format!("{key} column is {got:.0}px after a refresh, was {want:.0}px"));
    }
    Ok(got)
}

/// The arrow keys on the edge of the Title column move it 8 px each (issue #248).
async fn keyboard_resize(a: &Admin) -> Result<String, String> {
    a.eval::<bool>(
        "(document.querySelector('[data-testid=resize-title]').focus(), true)",
    )
    .await?;
    let before: f64 = a.eval(&width_of("title")).await?;
    for _ in 0..2 {
        a.eval::<bool>(&key("[data-testid=resize-title]", "ArrowRight")).await?;
    }
    a.wait_until(
        "the Title column grows by 16px",
        &format!("Math.abs(({}) - {}) < 1", width_of("title"), before + 16.0),
    )
    .await?;
    Ok(format!("two arrow presses took Title from {before:.0}px to {:.0}px", before + 16.0))
}

/// Enter on the edge fits the Title column to its content: no title is cut off at that width, and one arrow press narrower cuts one
/// (the fit is tight, not wider than the longest title). Returns the fitted width.
async fn fit_on_enter(a: &Admin, dragged: f64) -> Result<f64, String> {
    a.eval::<bool>(&key("[data-testid=resize-title]", "Enter")).await?;
    // Read once the grid has taken the new width, not the one it had before the key (issue #248 review: a flaky read).
    a.settled().await?;
    let fitted: f64 = a.eval(&width_of("title")).await?;
    let cut: bool = a.eval(TITLES_CUT).await?;
    if cut {
        return Err(format!("a title is cut off at {fitted:.0}px after Enter"));
    }
    a.eval::<bool>(&key("[data-testid=resize-title]", "ArrowLeft")).await?;
    a.wait_until("one press narrower", &format!("({}) < {fitted}", width_of("title"))).await?;
    let tight: bool = a.eval(TITLES_CUT).await?;
    if !tight {
        return Err(format!("Title at {fitted:.0}px after Enter is wider than its longest title"));
    }
    a.eval::<bool>(&key("[data-testid=resize-title]", "ArrowRight")).await?;
    a.wait_until("back to the fit", &format!("Math.abs(({}) - {fitted}) < 1", width_of("title"))).await?;
    double_click_fits(a, fitted).await?;
    if fitted >= dragged + 40.0 {
        return Err(format!("Enter made the Title column {fitted:.0}px, far from the {dragged:.0}px drag"));
    }
    Ok(fitted)
}

/// A double-click on the edge fits the column to its content too (issue #248 review: only Enter was checked): two arrow presses
/// make Title 16 px wider, and the double-click takes it back to the width Enter fitted. Extends `fit_on_enter`, which has the fit.
async fn double_click_fits(a: &Admin, fitted: f64) -> Result<(), String> {
    for _ in 0..2 {
        a.eval::<bool>(&key("[data-testid=resize-title]", "ArrowRight")).await?;
    }
    a.wait_until("16 px wider than the fit", &format!("Math.abs(({}) - {}) < 1", width_of("title"), fitted + 16.0)).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-title]", "dblclick", 300)).await?;
    let back = format!("Math.abs(({}) - {fitted}) < 1", width_of("title"));
    if a.wait_until("the double-click fit", &back).await.is_err() {
        let got: f64 = a.eval(&width_of("title")).await?;
        return Err(format!("a double-click on the edge left Title at {got:.0}px, not its content's {fitted:.0}px"));
    }
    Ok(())
}

/// Is one of the title cells of the rows cut off (its text is wider than its box)?
const TITLES_CUT: &str = "(() => { const heads = [...document.querySelectorAll('.dt-head-row .dt-cell')]; \
    const i = heads.findIndex(h => h.dataset.testid === 'th-title'); \
    return [...document.querySelectorAll('[data-testid=item-row]')].some(r => { const el = r.children[i].firstElementChild; \
    return !!el && el.scrollWidth > el.clientWidth + 1; }); })()";

/// The first cut-off title cell: its width, its value's width and room, and the cell's padding and border.
const CUT_WHY: &str = "(() => { const heads = [...document.querySelectorAll('.dt-head-row .dt-cell')]; \
    const i = heads.findIndex(h => h.dataset.testid === 'th-title'); const h = heads[i]; \
    const r = [...document.querySelectorAll('[data-testid=item-row]')].map(r => r.children[i]).find(c => c.firstElementChild && c.firstElementChild.scrollWidth > c.firstElementChild.clientWidth + 1); \
    if (!r) return 'none'; const s = getComputedStyle(r), el = r.firstElementChild; \
    return `\"${el.textContent}\" needs ${el.scrollWidth}px of ${el.clientWidth}px in a cell of ${Math.round(r.getBoundingClientRect().width)}px (padding ${s.paddingLeft} ${s.paddingRight}, header ${Math.round(h.getBoundingClientRect().width)}px, ${h.className})`; })()";

/// A key press on an element, as the browser would send it.
fn key(selector: &str, name: &str) -> String {
    format!(
        "(() => {{ const el = document.querySelector({selector:?}); if (!el) return false; \
         el.dispatchEvent(new KeyboardEvent('keydown', {{ key: {name:?}, bubbles: true, cancelable: true }})); return true; }})()"
    )
}

/// The list and its open Columns menu at a wide window and at a phone width, after the widths were set (issue #248), with what its
/// review measured checked on each (`table_look.rs`). Whatever happens, the menu is closed, Title unpinned and the window back at
/// 1280 px for the steps after this one.
pub(super) async fn pictures(a: &Admin) -> Result<(), String> {
    std::fs::create_dir_all("shots/review-248").map_err(|e| e.to_string())?;
    std::fs::create_dir_all("shots/review-489").map_err(|e| e.to_string())?;
    let shot = shots(a).await;
    let closed = close_menu(a).await;
    let unpinned = unpin_title(a).await;
    a.resize(1280, 800).await?;
    shot.and(closed).and(unpinned)?;
    // Issue #489: the same menu look rules on the fields page, which has an actions column, in both themes.
    let fields = fields_pictures(a).await;
    a.resize(1280, 800).await?;
    fields
}

/// The articles list and its menu in the default theme (issue #248), then the menu again in the light and the dark theme (issue #489).
async fn shots(a: &Admin) -> Result<(), String> {
    list_pictures(a).await?;
    let before = theme_now(a).await?;
    let done = menu_themes(a).await;
    let back = restore_theme(a, &before).await;
    done.and(back)
}

async fn list_pictures(a: &Admin) -> Result<(), String> {
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.wait("[data-testid=item-row]").await?;
        a.settled().await?;
        a.screenshot(std::path::Path::new(&format!("shots/review-248/articles-{width}.png"))).await?;
        // The header look matters only on a wide window, so it is read only there (#737).
        if width >= 900 {
            let off = a.read_steady(HEAD_OFF, STEADY_LIMIT).await?;
            if !off.is_empty() {
                return Err(format!("at {width} px the header cells do not line up with the cells under them: {off}"));
            }
        }
        let look = a.read_steady(&if width >= 900 { wide_faults() } else { phone_faults() }, STEADY_LIMIT).await?;
        if !look.is_empty() {
            return Err(format!("the list at {width} px: {look}"));
        }
        open_menu(a).await?;
        // On a wide window a pinned column shows in the picture how its pin looks.
        if width >= 900 {
            a.click("[data-testid=col-pin-title]").await?;
            a.wait_until("Title pinned", "document.querySelector('[data-testid=th-title]')?.classList.contains('pinned') === true").await?;
            a.settled().await?;
            // The line of a pinned column must not take room from its values (a fitted title was cut by its 1 px border).
            // Read why while the column is still pinned; `pictures` closes the menu and unpins Title afterwards.
            if a.eval::<bool>(TITLES_CUT).await? {
                let why: String = a.eval(CUT_WHY).await.unwrap_or_default();
                return Err(format!("a title is cut off once the Title column is pinned: {why}"));
            }
        }
        a.settled().await?;
        a.screenshot(std::path::Path::new(&format!("shots/review-248/columns-menu-{width}.png"))).await?;
        let faults = a.read_steady(&format!("[{MENU_ROW_FAULTS}, {MENU_FAULTS}, {MENU_LOOK_FAULTS}].filter(Boolean).join('; ')"), STEADY_LIMIT).await?;
        close_menu(a).await?;
        unpin_title(a).await?;
        if !faults.is_empty() {
            return Err(format!("the Columns menu at {width} px: {faults}"));
        }
    }
    Ok(())
}

/// Unpin the Title column when it is pinned, from the Columns menu, and give every column its first width again.
async fn unpin_title(a: &Admin) -> Result<(), String> {
    const PINNED: &str = "document.querySelector('[data-testid=th-title]')?.classList.contains('pinned') === true";
    if !a.eval::<bool>(PINNED).await? {
        return Ok(());
    }
    open_menu(a).await?;
    a.click("[data-testid=col-pin-title]").await?;
    a.wait_until("Title unpinned", &format!("!({PINNED})")).await?;
    // Unpinned, Title keeps the width it was pinned at (issue #1213): Reset gives the first layout back.
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await
}

/// The header cells whose left edge or width differs from the cell under them in the first row, with their classes and style.
const HEAD_OFF: &str = "(() => { const head = [...document.querySelectorAll('.dt-head-row > .dt-cell')]; \
    const row = document.querySelector('[data-testid=item-row]'); if (!row) return 'no row'; \
    return head.map((h, i) => { const c = row.children[i]; if (!c) return ''; const a = h.getBoundingClientRect(), b = c.getBoundingClientRect(); \
    return Math.abs(a.left - b.left) > 1 || Math.abs(a.width - b.width) > 1 ? `${h.dataset.testid || h.className} ${Math.round(a.left)}+${Math.round(a.width)} over ${Math.round(b.left)}+${Math.round(b.width)} (${h.className}; ${h.getAttribute('style') || ''})` : ''; \
    }).filter(Boolean).join(', ') + (document.querySelector('.dt-scroll')?.scrollLeft ? ' scrolled ' + document.querySelector('.dt-scroll').scrollLeft : ''); })()";

/// What is wrong with the rows of the Columns menu on a phone: a small button under 44 px, or buttons of one row not lined up.
const MENU_ROW_FAULTS: &str = "(() => { if (innerWidth > 600) return ''; const out = []; for (const row of document.querySelectorAll('[data-testid=columns-popover] .dt-menu-item')) { \
    const b = [...row.querySelectorAll('.dt-mini')].filter(el => el.getClientRects().length).map(el => el.getBoundingClientRect()); \
    if (b.some(r => r.width < 44 || r.height < 44)) out.push('a button under 44px'); \
    if (b.some(r => Math.abs(r.top - b[0].top) > 1 || Math.abs(r.height - b[0].height) > 1)) out.push('buttons not in one line'); } \
    return [...new Set(out)].join(', '); })()";

#[cfg(test)]
mod tests {
    // Closest existing test: `steps/ui/review_403.rs` reads source files with `include_str!`; it checks other files, so it cannot be extended.
    #[test]
    fn table_resize_reads_its_faults_steadily() {
        let src = include_str!("table_resize.rs");
        let code = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(!code.contains("a.eval(&if width >= 900"), "the faults are read once, not steadily");
        assert!(!code.contains("a.eval(HEAD_OFF)"), "the header look is read once, not steadily");
        assert!(code.contains("read_steady"), "the look reads use `read_steady`");
        // #737, #855: no menu fault is read with a single `eval`, at any call site (also wrapped or through a variable), and the
        // header look is read exactly once, where it is used (>= 900 px).
        let single: Vec<String> = super::super::eval_sites::eval_args(code).into_iter().filter(|a| a.contains("MENU_")).collect();
        assert!(single.is_empty(), "a menu fault is read once, not steadily: {single:?}");
        let reads = code.matches("HEAD_OFF").count() - code.matches("const HEAD_OFF").count();
        assert_eq!(reads, 1, "HEAD_OFF is read exactly once");
        let before = code.split("let off = a.read_steady(HEAD_OFF").next().unwrap_or("");
        assert!(before.trim_end().ends_with("if width >= 900 {"), "HEAD_OFF is read only at >= 900 px");
    }
}
