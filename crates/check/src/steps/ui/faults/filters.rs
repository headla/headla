//! The filters of the activity list, beside the open details panel and in a narrow window (issues #1167 and #1208): where the days box wraps onto a row of its own it ends
//! where the row above it ends, and where it fits beside the selects it stays on their row. Only the filters are measured here: the cut cells of
//! the table beside them are #1216. The closest state is the articles list with the panel open in `STATES`, whose filters do not wrap.

mod refit;
mod room;

use super::{faults, open, prepare, scope_of};
use crate::driver::Admin;

pub(super) const PATH: &str = "/admin/activity";

/// What is done on the page before it is measured, and the part of it that is measured.
const PANEL: &[&str] = &["aside:open", "scope:[data-testid=activity-filters]"];

/// A window, and whether the largest text size is on in it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Window {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) larger: bool,
}

const fn window(width: u32, height: u32, larger: bool) -> Window {
    Window { width, height, larger }
}

/// A small laptop, measured in the right-to-left language too.
pub(super) const LAPTOP: Window = window(1280, 800, false);

/// The narrowest window that keeps the panel beside the list (under it the panel slides over the page): the bar just holds the three selects.
pub(super) const TIGHT: Window = window(1200, 800, false);

/// The same window with the largest text: no three selects fit on a row.
pub(super) const TIGHT_LARGE: Window = window(1200, 800, true);

/// The windows where the empty days share the row of the selects beside the open panel (issues #409, #1167 and #1740).
const ONE_ROW: [Window; 2] = [window(1440, 900, false), window(1536, 900, false)];

/// The windows where the days box wraps: beside the open panel, and at 1024 px, where the panel is shut.
const WRAPPED: [Window; 4] = [LAPTOP, TIGHT, TIGHT_LARGE, window(1024, 800, false)];

/// A phone: the panel stays shut and the filters are folded behind one button.
const PHONE: Window = window(390, 844, false);

impl Window {
    /// From this width on the panel stands beside the list; in a narrower window it lies over the filters, so it stays shut.
    fn has_panel(self) -> bool {
        self.width >= TIGHT.width
    }

    /// The name of this window in a fault.
    fn place(self) -> String {
        let panel = if self.has_panel() { " with the panel open" } else { "" };
        format!("{PATH} at {} px{panel}{}", self.width, if self.larger { " in the largest text" } else { "" })
    }

    /// The name of its picture.
    fn picture(self) -> String {
        format!("activity-{}{}.png", self.width, if self.larger { "-large-text" } else { "" })
    }
}

/// Whether the words of the days box ("any day", or the day picked) are cut off by their box.
const CUT_DAYS: &str = "(() => { const pen = document.createElement('canvas').getContext('2d'); \
    return [...document.querySelectorAll('[data-testid=filter-when] input')].flatMap((i) => { const s = getComputedStyle(i); pen.font = s.fontWeight + ' ' + s.fontSize + ' ' + s.fontFamily; \
      const words = pen.measureText(i.value || i.placeholder).width, room = i.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight); \
      return words > room + 1 ? ['cut-off: the days box shows ' + Math.round(room) + ' of ' + Math.round(words) + ' px of \"' + (i.value || i.placeholder) + '\"'] : []; }); })()";

/// The Columns button beside the filters shows its icon alone when the panel is open: the icon stands in the middle of the button (1 px allowed).
const ICON_CENTRED: &str = "(() => { const b = document.querySelector('[data-testid=columns-menu]'), i = b && b.querySelector('svg'); if (!i) return ['no icon on the Columns button']; \
    const mid = (e) => { const r = e.getBoundingClientRect(); return (r.left + r.right) / 2; }, off = Math.round((mid(i) - mid(b)) * 10) / 10; \
    return Math.abs(off) > 1 ? ['align: the icon of the Columns button is ' + off + ' px from the middle of the button'] : []; })()";

/// The selects have one width and show their words whole while nothing is picked, the last filter of the first row stands one gap (16 px at most) from
/// the Columns button. The words "From" and "to" of the days box stand inside it, 8 px or more from its edge.
const EVEN: &str = "(() => { const box = (e) => e.getBoundingClientRect(), out = [], cols = document.querySelector('[data-testid=columns-menu]'); \
    const picks = [...document.querySelectorAll('[data-testid=activity-filters] > .select-box')], wide = picks.map((e) => Math.round(box(e).width)); \
    if (picks.length !== 3 || !cols) return ['the three selects and the Columns button are not on the page']; \
    if (Math.max(...wide) - Math.min(...wide) > 1) out.push('columns: the selects have different widths (' + wide.join(' / ') + ' px)'); \
    for (const e of picks) { const v = e.querySelector('.select-value, .select-placeholder'); if (v.scrollWidth > v.clientWidth + 1) out.push('cut-off: a select cuts \"' + v.textContent + '\"'); } \
    const row = [...picks, document.querySelector('[data-testid=filter-when]')], first = row.filter((e) => Math.abs(box(e).top - box(picks[0]).top) <= 2).at(-1); \
    const space = Math.round(Math.max(box(cols).left - box(first).right, box(first).left - box(cols).right)); \
    if (space > 16) out.push('align: ' + space + ' px stand empty between the filters and the Columns button'); \
    const days = box(document.querySelector('[data-testid=filter-when] .range-box')); \
    for (const e of document.querySelectorAll('[data-testid=filter-when] .range-sep')) { const rg = document.createRange(); rg.selectNodeContents(e); const t = rg.getBoundingClientRect(); \
      if (t.left < days.left + 8 || t.right > days.right - 8) out.push('align: the word \"' + e.textContent + '\" stands on the edge of the days box'); } \
    return out; })()";

/// The footer of a list of several pages in this card: a card narrower than its controls cut the page buttons off. The demo may have too few entries
/// for a second page, so a footer with the markup of `data_table/footer.rs` is put in the card, measured and taken out.
const FOOTER: &str = "(() => { const card = document.querySelector('[data-testid=table-card]'); if (!card) return ['no table card']; \
    const f = document.createElement('div'); f.className = 'pagination-bar dt-footer'; \
    f.innerHTML = '<span class=\"dimmed small\">1–25 of 126 entries</span><div class=\"grow\"></div><div class=\"select-box w-150 sm\"><button class=\"select-trigger\">25 per page</button></div>' \
      + '<nav class=\"pagination\">' + ['‹', '1', '2', '3', '›'].map((t) => '<button class=\"page-btn\">' + t + '</button>').join('') + '</nav>'; \
    card.append(f); const b = f.getBoundingClientRect(); \
    const out = [...f.querySelectorAll('button')].filter((e) => { const r = e.getBoundingClientRect(); return r.left < b.left || r.right > b.right + 0.5 || r.bottom > b.bottom + 0.5; }) \
      .map((e) => 'cut-off: the footer of the table cuts its button ' + e.textContent); \
    f.remove(); return out; })()";

/// Where each filter stands in the bar and how wide it is, `left/top/width` of the four of them.
const PLACES: &str = "(() => { const bar = document.querySelector('[data-testid=activity-filters]'), o = bar.getBoundingClientRect(); \
    return [...bar.children].map((e) => { const b = e.getBoundingClientRect(); return [b.left - o.left, b.top - o.top, b.width].map(Math.round).join('/'); }).join(' '); })()";

/// The value of the longest choice in the open list.
const LONGEST: &str = "[...document.querySelectorAll('.popover [role=option]')].sort((a, b) => b.innerText.length - a.innerText.length)[0]?.dataset.value || ''";

/// On a phone the Filter button is the only control of its row, so it is as wide as the bar inside its padding (2 px allowed).
const FOLD_FILLS: &str = "(() => { const b = document.querySelector('[data-testid=activity-filters-toggle]'), bar = b && b.closest('.dt-toolbar'); if (!bar) return ['no Filter button']; \
    const s = getComputedStyle(bar), room = bar.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight), off = Math.round(room - b.getBoundingClientRect().width); \
    return Math.abs(off) > 2 ? ['align: ' + off + ' px stand empty beside the Filter button'] : []; })()";

/// Measure the filters in every window of [`WRAPPED`], then the window where they fit on one row, and take the review pictures. Returns the
/// number of windows measured and the faults.
pub(super) async fn check(a: &Admin) -> (usize, Vec<String>) {
    let mut found = vec![];
    for size in WRAPPED {
        found.extend(wrapped(a, size, "").await);
    }
    // A pick does not move the filters: where the bar is just wide enough for three selects, and where each has a row of its own.
    for size in [TIGHT, TIGHT_LARGE] {
        if let Err(e) = long_pick(a, size).await {
            found.push(format!("{}: {e}", size.place()));
        }
    }
    found.extend(room::check(a).await);
    for size in ONE_ROW {
        found.extend(days_keep_one_row(a, size).await);
    }
    match show(a, PHONE).await {
        Ok(()) => found.extend(faults(a, &PHONE.place(), FOLD_FILLS).await),
        Err(e) => found.push(format!("{}: {e}", PHONE.place())),
    }
    if let Err(e) = shoot(a).await {
        found.push(format!("{PATH}: the pictures of the filters: {e}"));
    }
    (WRAPPED.len() + ONE_ROW.len(), found)
}

/// The faults of the filters at one size with the panel open; `note` ends the name of the place (" in ar"). A days box that is not on the page, or
/// that has not wrapped, is a fault too: the rule would then have measured nothing.
pub(super) async fn wrapped(a: &Admin, size: Window, note: &str) -> Vec<String> {
    let place = format!("{}{note}", size.place());
    let mut found = match looked_at(a, size, &place).await {
        Ok(found) => found,
        Err(e) => return vec![format!("{place}: {e}")],
    };
    match a.eval::<u32>("window.__rowEndsMeasured || 0").await {
        Ok(0) => found.push(format!("{place}: the days box is missing or has not wrapped, so its width was not measured")),
        Ok(_) => {}
        Err(e) => found.push(format!("{place}: could not count the wrapped blocks: {e}")),
    }
    found
}

/// The faults of the filters in one window, whether or not the days box wraps.
async fn looked_at(a: &Admin, size: Window, place: &str) -> Result<Vec<String>, String> {
    show(a, size).await?;
    let mut found = faults(a, place, &scope_of(PANEL)).await;
    for rule in [CUT_DAYS, ICON_CENTRED, EVEN, FOOTER] {
        found.extend(faults(a, place, rule).await);
    }
    Ok(found)
}

/// Pick the longest address in the filter of people: every filter keeps its place and its width, and the address ends in dots where the select is
/// too narrow for it ([`TIGHT`]). Without that cut the pick would prove nothing.
async fn long_pick(a: &Admin, size: Window) -> Result<(), String> {
    show(a, size).await?;
    let before: String = a.eval(PLACES).await?;
    a.click("[data-testid=filter-user]").await?;
    a.wait(".popover [role=option]:nth-child(2)").await?;
    let longest: String = a.eval(LONGEST).await?;
    a.click(&format!(".popover [role=option][data-value={longest:?}]")).await?;
    a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    a.settled().await?;
    let after: String = a.eval(PLACES).await?;
    if after != before {
        return Err(format!("a long pick moves the filters (left/top/width): {before} before, {after} after"));
    }
    let cut: bool = a
        .eval("(() => { const v = document.querySelector('[data-testid=activity-filters] > .select-box:nth-child(3) .select-value'); return v.scrollWidth > v.clientWidth + 1; })()")
        .await?;
    if size == TIGHT && !cut {
        return Err("the longest address fits its select, so the check of a long pick proves nothing".to_string());
    }
    Ok(())
}

/// The activity list in one window, with the panel open where there is room for it beside the list.
pub(super) async fn show(a: &Admin, size: Window) -> Result<(), String> {
    a.resize(size.width, size.height).await?;
    a.wait_until("the layout", &format!("window.innerWidth === {}", size.width)).await?;
    open(a, PATH).await?;
    if size.has_panel() {
        prepare(a, PANEL).await?;
    } else {
        super::shut(a).await?;
    }
    if size.larger {
        a.eval::<bool>("(document.documentElement.dataset.textSize = 'larger', true)").await?;
    }
    a.settled().await
}

/// Where the days box fits beside the selects it stays on their row (issue #409, kept by #1167): from 1440 px on with the panel open, where the
/// bar is about 730 px and the box has its natural width (issue #1740). The rules of a wrapped bar hold here too.
async fn days_keep_one_row(a: &Admin, size: Window) -> Vec<String> {
    let place = size.place();
    let js = "(() => { const s = document.querySelector('[data-testid=filter-user]'), d = document.querySelector('[data-testid=filter-when]'); \
        return Math.round(Math.abs(s.getBoundingClientRect().top - d.getBoundingClientRect().top)); })()";
    let measured = async {
        let mut found = looked_at(a, size, &place).await?;
        let off: u32 = a.eval(js).await?;
        if off > 2 {
            found.push(format!("{place}: the days box wrapped although the filters fit on one row ({off} px lower)"));
        }
        Ok::<_, String>(found)
    };
    measured.await.unwrap_or_else(|e| vec![format!("{place}: the one-row check of the filters: {e}")])
}

/// Pictures of the activity list, `shots/review-1208/activity-<width>.png`: the windows of [`ONE_ROW`] and [`WRAPPED`] and a phone.
async fn shoot(a: &Admin) -> Result<(), String> {
    let dir = crate::shots::review_dir(1208).await?;
    for size in ONE_ROW.into_iter().chain(WRAPPED).chain([PHONE]) {
        show(a, size).await?;
        a.screenshot(&dir.join(size.picture())).await?;
    }
    Ok(())
}
