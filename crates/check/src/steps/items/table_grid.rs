//! The shared data table is one grid (issue #1212): the column template is written once, on the grid, and the header and every row take
//! it. So a width change touches one element, and a cell stands exactly under its heading. Part of the `table` step.
//!
//! Closest existing check: `HEAD_OFF` in `table_resize.rs`. It compares the header with the first row only, at 1440 px and not scrolled,
//! and allows 1 px, and that file is at the size limit; these look at every row, at two widths, scrolled too.

use super::datatable::{close_menu, mouse, open_menu};
use crate::driver::steady::STEADY_LIMIT;
use crate::driver::Admin;

/// How many elements hold the column template, and how many rows the list shows: "1 for 6 rows".
const TEMPLATES: &str = "(() => { const grid = document.querySelector('.dt-grid'); \
    const has = el => (el.getAttribute('style') || '').includes('--dt-cols:'); \
    return [grid, ...grid.querySelectorAll('*')].filter(has).length + ' for ' + grid.querySelectorAll('.dt-body-row').length + ' rows'; })()";

/// Note every element of the grid whose style changes from now on.
const WATCH_STYLES: &str = "(() => { const seen = window.__dtStyled = new Set(); \
    window.__dtWatch = new MutationObserver(l => l.forEach(m => { if (m.oldValue !== m.target.getAttribute('style')) seen.add(m.target); })); \
    window.__dtWatch.observe(document.querySelector('.dt-grid'), { subtree: true, attributes: true, attributeOldValue: true, attributeFilter: ['style'] }); return true; })()";

/// Stop noting and say which elements changed: "1: dt-grid".
const STYLED: &str = "(() => { window.__dtWatch.disconnect(); const els = [...window.__dtStyled]; delete window.__dtWatch; delete window.__dtStyled; \
    return els.length + ': ' + [...new Set(els.map(e => e.className))].join(', '); })()";

/// The cells whose left or right edge is more than 0.5 px off their heading's, in every row; "no rows" when there is nothing to compare.
const OFF_COLUMN: &str = "(() => { const box = e => e.getBoundingClientRect(); const heads = [...document.querySelectorAll('.dt-head-row > .dt-cell')].map(box); \
    const rows = [...document.querySelectorAll('.dt-body-row')]; if (!rows.length || !heads.length) return 'no rows'; const out = []; \
    rows.forEach((r, n) => { const cells = [...r.children].map(box); if (cells.length !== heads.length) out.push(`row ${n + 1} has ${cells.length} cells under ${heads.length} headings`); \
      cells.forEach((c, i) => { const h = heads[i]; if (h && (Math.abs(c.left - h.left) > 0.5 || Math.abs(c.right - h.right) > 0.5)) out.push(`row ${n + 1} cell ${i + 1}: ${c.left}-${c.right} under ${h.left}-${h.right}`); }); }); \
    return out.slice(0, 5).join('; '); })()";

/// Scroll the list 100 px sideways and say where it stands.
const SCROLL_100: &str = "(() => { const b = document.querySelector('.dt-scroll'); b.scrollLeft = 100; return b.scrollLeft; })()";

/// The fewest rows the list must show for the template count to mean something: the demo's articles (the old code gave one more element than rows).
const MIN_ROWS: usize = 6;

/// Split "1 for 6 rows" into the number of elements with the template and the number of rows.
fn parse_templates(found: &str) -> Option<(usize, usize)> {
    let (elements, rest) = found.split_once(" for ")?;
    Some((elements.parse().ok()?, rest.strip_suffix(" rows")?.parse().ok()?))
}

/// The template is on one element, whatever the number of rows (one more than the rows before issue #1212: 7 for the demo's 6), and the
/// list shows at least `MIN_ROWS` rows, so a list that lost its rows cannot pass.
async fn one_template(a: &Admin) -> Result<String, String> {
    let found: String = a.eval(TEMPLATES).await?;
    template_verdict(&found)
}

/// The verdict on the answer "1 for 6 rows": one element with the template and at least `MIN_ROWS` rows pass.
fn template_verdict(found: &str) -> Result<String, String> {
    match parse_templates(found) {
        Some((1, rows)) if rows >= MIN_ROWS => Ok(found.to_string()),
        Some((1, rows)) => Err(format!("one_template: the list shows {rows} rows, at least {MIN_ROWS} are needed to measure it")),
        _ => Err(format!("one_template: elements that hold the column template: {found}, not 1")),
    }
}

/// Dragging a column's edge by 40 px changes the style of the grid alone (the header and every row before issue #1212).
async fn one_change_per_drag(a: &Admin) -> Result<String, String> {
    a.eval::<bool>(WATCH_STYLES).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-title]", "mousedown", 300)).await?;
    a.wait("[data-testid=resize-overlay]").await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mousemove", 340)).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mouseup", 340)).await?;
    a.wait_until("the drag to end", "!document.querySelector('[data-testid=resize-overlay]')").await?;
    a.settled().await?;
    let styled: String = a.eval(STYLED).await?;
    if !styled.starts_with("1: ") {
        return Err(format!("one_change_per_drag: elements whose style a drag of 40 px changed: {styled}, not 1"));
    }
    Ok(styled)
}

/// Every cell stands under its heading: at 1280 px, and at 920 px with the list scrolled 100 px sideways.
async fn columns_line_up(a: &Admin) -> Result<(), String> {
    for (width, height, scrolled) in [(1280, 800, false), (920, 700, true)] {
        a.resize(width, height).await?;
        a.settled().await?;
        if scrolled {
            let at: f64 = a.eval(SCROLL_100).await?;
            if (at - 100.0).abs() > 1.0 {
                return Err(format!("columns_line_up: the list at {width} px scrolled {at} px sideways, not 100"));
            }
        }
        let off = a.read_steady(OFF_COLUMN, STEADY_LIMIT).await?;
        if !off.is_empty() {
            return Err(format!("columns_line_up at {width} px: {off}"));
        }
    }
    Ok(())
}

/// The three checks on the open articles list, all of them named when they fail; then the first layout and the window's size again.
pub(super) async fn one_grid(a: &Admin) -> Result<String, String> {
    let (template, line, drag) = (one_template(a).await, columns_line_up(a).await, {
        a.resize(1280, 800).await?;
        a.settled().await?;
        one_change_per_drag(a).await
    });
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await?;
    match (template, line, drag) {
        (Ok(t), Ok(()), Ok(d)) => Ok(format!(
            "the column template is written once ({t}), a drag changed one style ({d}), every cell stands under its heading at 1280 px and scrolled at 920 px"
        )),
        (t, l, d) => Err([t.err(), l.err(), d.err()].into_iter().flatten().collect::<Vec<_>>().join(" | ")),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_templates, template_verdict};

    // No closest test: this file had none; the checks run in the browser, this one reads the answer of the first.
    #[test]
    fn the_template_answer_is_read_and_a_garbled_one_is_refused() {
        assert_eq!(parse_templates("1 for 6 rows"), Some((1, 6)));
        assert_eq!(parse_templates("7 for 6 rows"), Some((7, 6)));
        assert_eq!(parse_templates("1 for 0 rows"), Some((1, 0)));
        assert_eq!(parse_templates("one for six"), None);
        assert_eq!(parse_templates(""), None);
    }

    // Closest test: the one above (it reads the answer); this one judges it.
    #[test]
    fn the_template_verdict_needs_one_element_and_enough_rows() {
        assert_eq!(template_verdict("1 for 6 rows"), Ok("1 for 6 rows".to_string()));
        assert!(template_verdict("1 for 5 rows").unwrap_err().contains("5 rows"));
        assert!(template_verdict("1 for 0 rows").is_err());
        assert!(template_verdict("7 for 6 rows").unwrap_err().contains("not 1"));
        assert!(template_verdict("garbled").is_err());
    }
}
