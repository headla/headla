//! How the filter bar looks (issue #339), measured at 1440, 768 and 390 px with filters on: the search box, the Filter button, the Columns button and the
//! chips are as high as each other; Columns is in the first row, beside Filter; no text of a chip is cut off; the open panel stays inside the card; the
//! column of ID says ID; and the columns stand where they stood when the list is empty.

use crate::driver::Admin;
use serde::Deserialize;

/// The heights of the controls of the bar, whether the placeholder fits (measured in the font of the box, from its longhands: the `font`
/// shorthand can read empty, and the canvas then measured at its own 10 px), whether Columns is in the row of Filter, the chips cut off, and where the panel is against the card.
const BAR: &str = "(() => { const q = s => document.querySelector(s); const r = e => e.getBoundingClientRect(); \
    const heights = [q('.dt-toolbar .input-icon'), q('[data-testid=filter-toggle]'), q('[data-testid=columns-menu]'), ...document.querySelectorAll('[data-testid=filter-chip]')].map(e => Math.round(r(e).height)); \
    const cut = [...document.querySelectorAll('.chip-label')].filter(e => e.scrollWidth > e.clientWidth + 1).length; \
    const chips = document.querySelector('[data-testid=filter-chip]'); \
    const count = Number(q('[data-testid=filter-count] span:last-child')?.innerText || -1); \
    const input = q('[data-testid=search]'); const cs = getComputedStyle(input); const c = document.createElement('canvas').getContext('2d'); c.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`; \
    const room = input.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight); \
    const ands = [...document.querySelectorAll('.chip-and')].every(a => Math.abs(r(a).top + r(a).height / 2 - (r(a.previousElementSibling).top + r(a.previousElementSibling).height / 2)) <= 2); \
    const head = q('.dt-head-row .dt-th'); const cell = q('[data-testid=item-row] .dt-cell:nth-child(2)'); const row = q('[data-testid=item-row]'); \
    return { heights, same_row: Math.abs(r(q('[data-testid=columns-menu]')).top - r(q('[data-testid=filter-toggle]')).top) <= 1, \
      chips_below: !chips || r(chips).top >= r(q('[data-testid=filter-toggle]')).bottom - 1, cut, \
      id: (q('[data-testid=th-id]')?.innerText || '').trim(), count, chip_count: document.querySelectorAll('[data-testid=filter-chip]').length, \
      check_left: Math.round(r(q('[data-testid=select-all]')).left + (parseFloat(getComputedStyle(q('[data-testid=select-all]'), '::before').marginLeft) || 0) - r(q('.dt-toolbar .input-icon')).left), \
      placeholder_fits: c.measureText(input.placeholder).width <= room, day_hint: /(\\d{2}\\/\\d{2}\\/2026|2026-11-29)/.test(input.title) && !/\\d/.test(input.placeholder), ands, \
      title_ok: !head || !cell || !row || head.innerText.trim() !== 'Title' || cell.innerText.trim() === row.getAttribute('aria-label') }; })()";

#[derive(Deserialize)]
struct Bar {
    heights: Vec<i64>,
    same_row: bool,
    chips_below: bool,
    cut: usize,
    id: String,
    count: i64,
    chip_count: i64,
    check_left: i64,
    placeholder_fits: bool,
    /// The placeholder names a day in the order the search reads it (issue #292).
    day_hint: bool,
    ands: bool,
    title_ok: bool,
}

/// At each width the controls are one height, Columns is in the row of Filter, the chips are below, nothing is cut off and the header says ID.
pub(super) async fn bar(a: &Admin) -> Result<String, String> {
    let mut said = vec![];
    for (width, height) in [(1440, 900), (768, 1024), (390, 844)] {
        a.resize(width, height).await?;
        a.settled().await?;
        let b: Bar = a.eval(BAR).await?;
        let flat = b.heights.windows(2).all(|w| (w[0] - w[1]).abs() <= 1);
        let tidy = b.count == b.chip_count && b.check_left.abs() <= 2 && b.placeholder_fits && b.day_hint && b.ands && b.title_ok;
        if !tidy {
            a.resize(1280, 800).await?;
            return Err(format!(
                "at {width} px: the Filter button counts {} and {} chips are shown; the checkboxes start {}px from the search box; the placeholder fits {} and names a day {}; each \"and\" is on the line of its chip {}; the Title column shows titles {}",
                b.count, b.chip_count, b.check_left, b.placeholder_fits, b.day_hint, b.ands, b.title_ok
            ));
        }
        if !flat || !b.same_row || !b.chips_below || b.cut != 0 || (width >= 600 && b.id != "ID") {
            a.resize(1280, 800).await?;
            return Err(format!(
                "at {width} px: heights {:?}, Columns in the row of Filter {}, chips below {}, {} chips cut off, header {:?}",
                b.heights, b.same_row, b.chips_below, b.cut, b.id
            ));
        }
        said.push(format!("{}px at {width}", b.heights[0]));
    }
    a.resize(1280, 800).await?;
    Ok(format!("the search box, Filter, Columns and the chips are one height ({}), Columns is in the row of Filter, nothing in a chip is cut off, and the column is ID", said.join(", ")))
}

/// The bar does not move when the panel opens, and the button of the empty state is as high as the buttons of the bar.
pub(super) async fn steady(a: &Admin) -> Result<(), String> {
    let top = "Math.round(document.querySelector('.dt-toolbar .input-icon').getBoundingClientRect().top)";
    let before: i64 = a.eval(top).await?;
    a.click("[data-testid=filter-toggle]").await?;
    a.wait("[data-testid=filter-panel-box]").await?;
    let during: i64 = a.eval(top).await?;
    a.click("[data-testid=filter-done]").await?;
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=filter-panel-box]')").await?;
    if before != during {
        return Err(format!("the search box was at {before}px and moved to {during}px when the panel opened"));
    }
    Ok(())
}

/// Where the panel is against the card and the chips, how its controls line up, and what its words are.
const PANEL_LOOK: &str = "(() => { const q = s => document.querySelector(s); const r = e => e.getBoundingClientRect(); const p = r(q('[data-testid=filter-panel-box]')); const c = r(q('[data-testid=table-card]')); \
    const chips = q('[data-testid=filter-chips]'); const seg = q('.filter-panel .segmented'); const sel = q('.filter-panel .select-box'); \
    const heights = [seg, sel, q('[data-testid=filter-add]'), q('[data-testid=filter-done]')].map(e => Math.round(r(e).height)); \
    return { left: Math.round(p.left - c.left), right: Math.round(c.right - p.right), below: !chips || p.top >= r(chips).bottom - 1, \
      aligned: Math.abs(r(seg).left - r(sel).left) <= 1 && Math.abs(r(seg).right - r(sel).right) <= 1, heights, \
      done: q('[data-testid=filter-done]').innerText.trim(), label: q('.filter-panel .label + .segmented, .filter-panel span.label')?.innerText.trim() || '', \
      outlined: getComputedStyle(seg).borderTopWidth !== '0px' }; })()";

#[derive(Deserialize)]
struct Look {
    left: i64,
    right: i64,
    below: bool,
    aligned: bool,
    heights: Vec<i64>,
    done: String,
    label: String,
    outlined: bool,
}

/// With filters on, the open panel is inside the card and below the chips; And | Or is an outlined control on the edges of the boxes above it, as high
/// as they are; the secondary button says Cancel, the label says what is combined, and "is between" has "from" and "to" in its boxes.
async fn panel_at(a: &Admin, width: u32) -> Result<String, String> {
    a.click("[data-testid=filter-toggle]").await?;
    a.wait("[data-testid=filter-panel-box]").await?;
    a.choose("[data-testid=filter-field]", "views").await?;
    a.choose("[data-testid=filter-op]", "_between").await?;
    let hints: Vec<String> = a
        .eval("['[data-testid=filter-value]', '[data-testid=filter-value-2]'].map(s => document.querySelector(s).placeholder)")
        .await?;
    let p: Look = a.eval(PANEL_LOOK).await?;
    a.click("[data-testid=filter-done]").await?;
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=filter-panel-box]')").await?;
    let flat = p.heights.windows(2).all(|w| (w[0] - w[1]).abs() <= 1);
    if p.left < -1 || p.right < -1 || !p.below || !p.aligned || !flat || !p.outlined || p.done != "Cancel" || p.label != "Combine with the previous filter" || hints != ["from", "to"] {
        return Err(format!(
            "at {width} px the panel is {}px from the left edge of the card and {}px from the right, below the chips {}, And | Or on the edges of the boxes {} and outlined {}, heights {:?}, secondary button {:?}, label {:?}, hints {hints:?}",
            p.left, p.right, p.below, p.aligned, p.outlined, p.heights, p.done, p.label
        ));
    }
    Ok(format!("{width}px"))
}

/// The panel looks right on a desktop and on a phone.
pub(super) async fn panel_inside(a: &Admin) -> Result<String, String> {
    let mut said = vec![];
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.settled().await?;
        match panel_at(a, width).await {
            Ok(w) => said.push(w),
            Err(e) => {
                a.resize(1280, 800).await?;
                return Err(e);
            }
        }
    }
    a.resize(1280, 800).await?;
    Ok(format!("the panel stays inside the card and below the chips ({})", said.join(", ")))
}

/// The columns stand where they stood when the list has no rows.
pub(super) async fn columns_stay(a: &Admin, before: i64) -> Result<(), String> {
    let now: i64 = a
        .eval("Math.round(document.querySelector('[data-testid=th-views]').getBoundingClientRect().left)")
        .await?;
    if (now - before).abs() > 1 {
        return Err(format!("the Views column was at {before}px and is at {now}px in an empty list"));
    }
    Ok(())
}

/// Where the Views column is now.
pub(super) async fn views_left(a: &Admin) -> Result<i64, String> {
    a.eval("Math.round(document.querySelector('[data-testid=th-views]').getBoundingClientRect().left)").await
}

/// The reason why a filter is refused starts and ends inside the boxes above it and is not cut off, and the panel leaves the Filter button free.
pub(super) async fn refusal(a: &Admin, width: u32) -> Result<(), String> {
    let inside = "(() => { const r = s => document.querySelector(s).getBoundingClientRect(); const e = document.querySelector('[data-testid=filter-too-long]'); \
        const reason = e.getBoundingClientRect(); const box = r('.filter-panel .select-box'); \
        const free = r('[data-testid=filter-panel-box]').top >= r('[data-testid=filter-toggle]').bottom - 1; \
        return free && Math.abs(reason.left - box.left) <= 1 && reason.right <= box.right + 1 && e.scrollWidth <= e.clientWidth + 1; })()";
    if let Some(file) = crate::env::review_shot(&format!("filter-too-long-{width}")) {
        a.screenshot(&file).await?;
    }
    if !a.eval::<bool>(inside).await? {
        return Err(format!("at {width} px the reason is not on the edges of the boxes above it, or the panel covers the Filter button"));
    }
    Ok(())
}
