//! The room of a page-filling list in a low window or the largest text (issue #1302): the card keeps the heading and three rows, in both page shells,
//! and a list of fewer rows stays as low as its rows. The closest check is `FOOTER` in the parent module, which also puts a footer in the card;
//! it measures the footer's buttons, these measure the list.

use super::super::{faults, open, prepare, PANEL as ASIDE};
use super::refit;
use super::{show, Window, PATH, TIGHT, TIGHT_LARGE};
use crate::driver::Admin;

/// A page-filling list in the Settings hub.
const HUB_PATH: &str = "/admin/users";

/// A low window or the largest text must not squeeze a list to nothing (issue #1302). First a footer with the markup of `data_table/footer.rs` is put
/// in the card ([`FOOTER`] does the same and takes it out at once); the card then fits again ([`ROOM_FITS`]) and is measured by [`ROOM`].
const ROOM_ADD: &str = "(() => { const card = document.querySelector('[data-testid=table-card]'); if (!card) return false; \
    const f = document.createElement('div'); f.id = 'room-footer'; f.className = 'pagination-bar dt-footer'; \
    f.innerHTML = ['‹', '1', '2', '›'].map((t) => '<button class=\"page-btn\">' + t + '</button>').join(''); card.append(f); return true; })()";

/// The card clips nothing and is not scrolled itself: it stands as tall as its content, and the page (`.main`) scrolls instead.
const ROOM_FITS: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'); return c.scrollTop === 0 && c.scrollHeight <= c.clientHeight + 1; })()";

/// The numbers behind [`ROOM_FITS`], for a fault line.
const CARD_SIZES: &str = "(() => { const c = document.querySelector('[data-testid=table-card]'), s = c.querySelector('.dt-scroll'); \
    return 'card ' + c.className + ' scrollTop ' + c.scrollTop + ' scrollHeight ' + c.scrollHeight + ' clientHeight ' + c.clientHeight + ' min-height ' + c.style.minHeight + ' scroll box ' + s.clientHeight + '/' + s.scrollHeight; })()";

/// The scroll box is at least as high as the heading and the first three rows, and each of them, with every footer button, shows fully in the page
/// when only `.main` is scrolled (never the card, which clips by `overflow: hidden`).
const ROOM: &str = "(() => { const card = document.querySelector('[data-testid=table-card]'), main = document.querySelector('.main'), f = document.getElementById('room-footer'); \
    const rows = [...card.querySelectorAll('.dt-body-row:not(.dt-skeleton-row)')].slice(0, 3), head = card.querySelector('.dt-head'), box = card.querySelector('.dt-scroll'); \
    const high = (e) => e.getBoundingClientRect().height, out = []; \
    if (rows.length < 3) { f.remove(); return ['fewer than three rows, so no room was measured']; } \
    const need = Math.round(high(head) + rows.reduce((n, r) => n + high(r), 0)); \
    if (!box.style.minHeight) out.push('room: the scroll box of the list has no floor');\
    if (box.clientHeight + 1 < need) out.push('room: the list is ' + box.clientHeight + ' px high, its heading and three rows need ' + need + ' px'); \
    const seen = (e) => { const m = main.getBoundingClientRect(); let r = e.getBoundingClientRect(); \
      if (r.bottom > m.bottom) main.scrollTop += r.bottom - m.bottom; else if (r.top < m.top) main.scrollTop -= m.top - r.top; \
      r = e.getBoundingClientRect(); const c = card.getBoundingClientRect(); \
      return r.height > 0 && r.top >= Math.max(m.top, c.top, 0) - 1 && r.bottom <= Math.min(m.bottom, c.bottom, innerHeight) + 1; }; \
    if (!seen(head)) out.push('room: the heading of the list cannot be scrolled into view'); \
    rows.forEach((r, i) => { if (!seen(r)) out.push('room: row ' + (i + 1) + ' of the list cannot be scrolled fully into view'); }); \
    f.querySelectorAll('button').forEach((b) => { if (!seen(b)) out.push('room: the footer button ' + b.textContent + ' cannot be scrolled into view'); }); \
    f.remove(); main.scrollTop = 0; return out; })()";

/// The room of the list on `path` in one window ([`ROOM`]); the footer is taken out again whatever happens.
async fn room(a: &Admin, path: &str, size: Window) -> Vec<String> {
    let place = format!("{path} at {} px, {} px high{}", size.width, size.height, if size.larger { " in the largest text" } else { "" });
    if let Err(e) = a.resize(size.width, size.height).await {
        return vec![format!("{place}: {e}")];
    }
    let shown = async {
        open(a, path).await?;
        // The panel is open on both pages, whatever an earlier check left (the layout is remembered).
        prepare(a, &[ASIDE]).await?;
        if size.larger {
            a.eval::<bool>("(document.documentElement.dataset.textSize = 'larger', true)").await?;
        }
        a.settled().await?;
        if !a.eval::<bool>(ROOM_ADD).await? {
            return Err("no table card".to_string());
        }
        match a.wait_until("the card to fit its content", ROOM_FITS).await {
            Ok(()) => Ok(()),
            Err(e) => {
                let sizes: String = a.eval(CARD_SIZES).await.unwrap_or_default();
                Err(format!("{e} ({sizes})"))
            }
        }
    };
    match shown.await {
        Ok(()) => faults(a, &place, ROOM).await,
        Err(e) => vec![format!("{place}: {e}")],
    }
}

/// A squeezed list that a filter narrows to nothing stands as low as its content again: the floor the watch put on the card is gone (issue #1302).
/// The sign-ins of one collection that has none leave no row.
async fn floor_goes(a: &Admin) -> Result<Option<String>, String> {
    show(a, TIGHT_LARGE).await?;
    // The card had a floor with the full list, or the check below proves nothing.
    let before: String = a.eval("document.querySelector('[data-testid=table-card]').style.minHeight").await?;
    if before.is_empty() {
        return Ok(Some(format!("{PATH} in the largest text: the card has no floor with the full list, so its release was not measured")));
    }
    a.click("[data-testid=filter-action]").await?;
    a.wait(".popover [role=option][data-value=login]").await?;
    a.click(".popover [role=option][data-value=login]").await?;
    a.settled().await?;
    a.click("[data-testid=filter-collection]").await?;
    a.wait(".popover [role=option]:nth-child(2)").await?;
    a.click(".popover [role=option]:last-child").await?;
    a.wait_until("the list to have no rows", "!document.querySelector('[data-testid=table-card] .dt-body-row:not(.dt-skeleton-row)')").await?;
    a.settled().await?;
    // The floor of the empty list is its message, not three rows: no band stands under it, and the box's own floor is no higher than its content.
    let stale: String = a.eval("(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'), high = (e) => e.getBoundingClientRect().height; \
        const head = s.querySelector('.dt-head'), message = s.querySelector('.empty'); if (!message) return 'the empty message is not in the scroll box'; \
        const need = (head ? high(head) : 0) + high(message), own = [...s.querySelectorAll('.dt-head, .empty, .dt-body-row')].reduce((n, e) => n + high(e), 0) + s.offsetHeight - s.clientHeight; \
        const floor = parseFloat(s.style.minHeight || '0'); \
        if (!s.style.minHeight) return 'the scroll box has no floor for the message of the empty list'; \
        if (s.clientHeight + 1 < need) return 'the scroll box is ' + s.clientHeight + ' px high, its heading and message need ' + Math.round(need) + ' px'; \
        return floor > own + 1 ? 'the scroll box keeps a floor of ' + Math.round(floor) + ' px for ' + Math.round(own) + ' px of content' : ''; })()").await?;
    let (clipped, slack): (bool, i32) = (a.eval(&format!("!{}", refit::FITS)).await?, a.eval(refit::SLACK).await?);
    if clipped || slack > 3 {
        return Ok(Some(format!("{PATH} in the largest text: the empty list is clipped or has a band of {slack} px under its message")));
    }
    Ok((!stale.is_empty()).then(|| format!("{PATH} in the largest text: a list with no rows: {stale}")))
}


/// The rows of the list that are drawn (not the loading bars).
const ROWS: &str = "document.querySelectorAll('[data-testid=table-card] .dt-body-row:not(.dt-skeleton-row)').length";

/// The empty band between the last row and the bottom of the scroll box (a bar across the bottom is not a band).
const BAND: &str = "(() => { const s = document.querySelector('[data-testid=table-card] .dt-scroll'), r = [...s.querySelectorAll('.dt-body-row:not(.dt-skeleton-row)')].at(-1); \
    return Math.round(s.getBoundingClientRect().bottom - r.getBoundingClientRect().bottom - (s.offsetHeight - s.clientHeight)); })()";

/// Every measure of this module: the room in both shells, then the floor of a list that loses its rows.
pub(super) async fn check(a: &Admin) -> Vec<String> {
    let mut found = vec![];
    for size in [TIGHT, TIGHT_LARGE] {
        found.extend(room(a, PATH, size).await);
        // The Settings hub is the other page shell: its list sits in a grid row of its own (`.hub-page`).
        found.extend(room(a, HUB_PATH, size).await);
    }
    match floor_goes(a).await {
        Ok(fault) => found.extend(fault),
        Err(e) => found.push(format!("{PATH}: the empty list check: {e}")),
    }
    for (name, run) in [("toolbar", refit::toolbar_changes(a).await), ("scrolled page", refit::page_stays(a).await), ("loading list", refit::loading_floor(a).await)] {
        match run {
            Ok(fault) => found.extend(fault),
            Err(e) => found.push(format!("{PATH}: the check of the {name}: {e}")),
        }
    }
    match few_rows(a).await {
        Ok(fault) => found.extend(fault),
        Err(e) => found.push(format!("{HUB_PATH}: the check of a list of one and two rows: {e}")),
    }
    found
}

/// The pieces (two to four letters of a word) of the cell with the name and address of each row that exactly `n` rows hold, the longest first. The search reads only some of
/// the text of a row, so the caller tries them.
const WORD_OF: &str = "((n) => { const cells = [...document.querySelectorAll('[data-testid=table-card] .dt-body-row:not(.dt-skeleton-row)')].map((r) => ([...r.querySelectorAll('.dt-cell')].map((c) => c.innerText).find((t) => t.includes('@')) || '').toLowerCase()); \
    const pieces = new Set(); for (const w of cells.flatMap((t) => t.split(/[^a-z0-9]+/))) for (let i = 0; i < w.length; i++) for (let l = 2; l <= 4 && i + l <= w.length; l++) pieces.add(w.slice(i, i + l)); \
    return [...pieces].filter((p) => cells.filter((t) => t.includes(p)).length === n).sort((x, y) => y.length - x.length); })";

/// Search the people list (largest text, so the floor is what holds it up) down to one row and to two rows, and look for a blank band under the last
/// row. A list that cannot be searched down to a size is a fault, as nothing was measured. The closest measure is [`room`], which needs three rows.
async fn few_rows(a: &Admin) -> Result<Vec<String>, String> {
    a.resize(TIGHT_LARGE.width, TIGHT_LARGE.height).await?;
    open(a, HUB_PATH).await?;
    a.eval::<bool>("(document.documentElement.dataset.textSize = 'larger', true)").await?;
    a.settled().await?;
    let mut found = vec![];
    for n in [1usize, 2] {
        let words: Vec<String> = a.eval(&format!("({WORD_OF})({n})")).await?;
        let mut measured = false;
        for word in words.iter().take(8) {
            a.click("[data-testid=user-search]").await?;
            a.insert_text(word).await?;
            a.settled().await?;
            let rows: usize = a.eval(ROWS).await?;
            if rows == n {
                measured = true;
                let band: i32 = a.eval(BAND).await?;
                if band > 2 {
                    found.push(format!("{HUB_PATH} in the largest text: a list of {n} row(s) has a blank band of {band} px under its last row"));
                }
            }
            a.select_all("[data-testid=user-search]").await?;
            a.erase().await?;
            a.wait_until("the whole list", &format!("{ROWS} >= 3")).await?;
            if measured {
                break;
            }
        }
        if !measured {
            let all: String = a.eval("[...document.querySelectorAll('[data-testid=table-card] .dt-body-row')].map((r) => r.innerText.replace(/\\s+/g, ' ')).join(' | ')").await?;
            found.push(format!("{HUB_PATH}: no search gave a list of {n} row(s), so it was not measured (words {words:?}; rows {all})"));
        }
    }
    Ok(found)
}
