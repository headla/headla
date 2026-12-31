//! The lists of issue #1169: the media library (the search box fills the free width and is as high as the view buttons), the Articles list (the
//! numbers of the ID column stand where their header stands, and the IDs run 1, 2, 3 …), the Activity filters (the days box shares the row of the
//! selects; no cell is cut), and the Users and tokens lists on a phone (no value wraps, the eye button has its own room, the panel button is
//! on the first line, the two buttons of the head are as wide as each other).

use super::{open, read};
use crate::driver::Admin;

/// What a list gives, in px.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    /// Free width between the search box and the view buttons, and the two heights.
    search_free: f64,
    search_height: f64,
    switch_height: f64,
    /// The columns whose values do not stand under their header, by header.
    misaligned: Vec<String>,
    /// The IDs of the rows, as shown.
    ids: Vec<String>,
    /// The days box stands below the selects.
    days_below: bool,
    /// The cells whose words are cut or wrap onto a second line.
    cut_cells: Vec<String>,
    /// The eye button is narrower or lower than a touch target, or lies over a value.
    eye_bad: String,
    /// How far the panel button is below the top of the title.
    toggle_low: f64,
    /// The widths of the two labelled buttons of the head.
    buttons: Vec<f64>,
}

/// The faults of the numbers `n`, each a sentence.
pub fn faults(n: &Numbers) -> Vec<String> {
    let mut out = vec![];
    if n.search_free > 24.0 {
        out.push(format!("the search box leaves {:.0} px of the toolbar unused", n.search_free));
    }
    if n.search_height > 0.0 && (n.search_height - n.switch_height).abs() > 1.0 {
        out.push(format!("the search box is {:.0} px high, the view buttons {:.0} px", n.search_height, n.switch_height));
    }
    if !n.misaligned.is_empty() {
        out.push(format!("the values do not stand under their header in {:?}", n.misaligned));
    }
    let numbers: Vec<i64> = n.ids.iter().filter_map(|i| i.parse().ok()).collect();
    if numbers.len() != n.ids.len() || numbers.windows(2).any(|w| w[0] >= w[1]) {
        out.push(format!("the IDs are not one after the other: {:?}", n.ids));
    }
    if n.days_below {
        out.push("the days box is on a row of its own under the selects".into());
    }
    if !n.cut_cells.is_empty() {
        out.push(format!("cells are cut or wrap: {:?}", n.cut_cells));
    }
    if !n.eye_bad.is_empty() {
        out.push(format!("the eye button: {}", n.eye_bad));
    }
    if n.toggle_low > 8.0 {
        out.push(format!("the panel button sits {:.0} px below the top of the title", n.toggle_low));
    }
    if n.buttons.len() == 2 && (n.buttons[0] - n.buttons[1]).abs() > 1.0 {
        out.push(format!("the two buttons of the head are {:.0} and {:.0} px wide", n.buttons[0], n.buttons[1]));
    }
    out
}

const LIBRARY: &str = "(() => { const q = s => document.querySelector(s), R = e => e.getBoundingClientRect(); const s = R(q('.media-toolbar .input')), v = R(q('.media-switch .icon-btn'));
  return JSON.stringify({ searchFree: R(q('.media-toolbar')).right - R(q('.media-switch')).right - 8, searchHeight: s.height, switchHeight: v.height }); })()";

/// The header label of each column of the table, and the first value under it: a number column ends where its header ends, any other starts there.
const COLUMNS: &str = "(() => { const ink = e => { const r = document.createRange(); const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); const t = w.nextNode(); r.selectNodeContents(t || e); return r.getBoundingClientRect(); };
  const head = [...document.querySelectorAll('.dt-head-row > .dt-cell')], row = [...document.querySelector('.dt-body-row').children], bad = [];
  head.forEach((h, i) => { const label = h.querySelector('.dt-label'), c = row[i]; if (!label || !c || c.querySelector('.badge, .avatar') || !c.textContent.trim()) return;
    const l = ink(label), v = ink(c), end = h.classList.contains('numeric'); if (Math.abs(end ? l.right - v.right : l.left - v.left) > 2) bad.push(`${label.textContent.trim()} (header ${Math.round(l.left)}-${Math.round(l.right)}, value ${Math.round(v.left)}-${Math.round(v.right)}, ${end ? 'number' : 'text'})`); });
  const ids = [...document.querySelectorAll('.dt-body-row')].map(r => r.querySelector('.dt-cell:not(.dt-select)')?.textContent.trim());
  return JSON.stringify({ misaligned: bad, ids }); })()";

const ACTIVITY: &str = "(() => { const R = e => e.getBoundingClientRect(), a = R(document.querySelector('[data-testid=filter-action]')), d = R(document.querySelector('[data-testid=filter-when]'));
  return JSON.stringify({ daysBelow: d.top > a.bottom - 4, cutCells: cut() }); function cut() { return [...document.querySelectorAll('.dt-body-row .dt-cell > :is(span, div)')].filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.textContent.trim()); } })()";

const CARDS: &str = "(() => { const R = e => e.getBoundingClientRect(), words = e => { const r = document.createRange(); r.selectNodeContents(e); return r; }, texts = e => { const out = [], w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); for (let n = w.nextNode(); n; n = w.nextNode()) if (n.textContent.trim()) { const r = document.createRange(); r.selectNodeContents(n); out.push(r); } return out; };
  const cells = [...document.querySelectorAll('.dt-body-row .dt-cell:not(.dt-select)')], cut = [], eye = document.querySelector('.dt-body-row .dt-preview, .dt-body-row .pinned-end');
  for (const c of cells) { if (c === eye || c.contains(eye) || !c.textContent.trim()) continue; const wraps = texts(c).some(t => new Set([...t.getClientRects()].map(r => Math.round(r.top))).size > 1); if (wraps || [...c.children].some(e => e.scrollWidth > e.clientWidth + 1)) cut.push(c.textContent.trim()); }
  const b = eye?.querySelector('button, .icon-btn') || eye, r = b ? R(b) : null; let bad = '';
  if (r && (r.width < 43 || r.height < 43)) bad = `${Math.round(r.width)} x ${Math.round(r.height)} px`;
  else if (r) for (const c of cells) { if (c === eye || c.contains(eye) || !c.textContent.trim()) continue; const w = words(c).getBoundingClientRect(); if (w.left < r.right && w.right > r.left && w.top < r.bottom && w.bottom > r.top) { bad = `it lies over ${c.textContent.trim()}`; break; } }
  const title = R(document.querySelector('.page-head .title')), toggle = document.querySelector('.page-head .aside-toggle'), btns = [...document.querySelectorAll('.page-head .page-actions > .btn:not(.icon-btn)')].map(x => R(x).width);
  return JSON.stringify({ cutCells: cut, eyeBad: bad, toggleLow: toggle ? R(toggle).top - title.top : 0, buttons: btns }); })()";

/// The library at `w` px.
pub async fn library(a: &Admin, w: u32) -> Result<Vec<String>, String> {
    open(a, ("/admin/files", "library"), (w, 900), false).await?;
    let n: Numbers = read(a, LIBRARY).await?;
    Ok(faults(&n).into_iter().map(|f| format!("library at {w} px: {f}")).collect())
}

/// The Articles list at `w` px, and the Activity filters when `w` is wide.
pub async fn tables(a: &Admin, w: u32) -> Result<Vec<String>, String> {
    let mut found = vec![];
    open(a, ("/admin/content/articles", "articles"), (w, 900), false).await?;
    let n: Numbers = read(a, COLUMNS).await?;
    found.extend(faults(&n).into_iter().map(|f| format!("articles at {w} px: {f}")));
    open(a, ("/admin/activity", "activity"), (w, 900), false).await?;
    let n: Numbers = read(a, ACTIVITY).await?;
    found.extend(faults(&n).into_iter().map(|f| format!("activity at {w} px: {f}")));
    Ok(found)
}

/// The Users and the tokens lists on a phone.
pub async fn phone(a: &Admin) -> Result<Vec<String>, String> {
    let mut found = vec![];
    for (path, name) in [("/admin/users", "users"), ("/admin/tokens", "tokens")] {
        open(a, (path, name), (390, 844), false).await?;
        let n: Numbers = read(a, CARDS).await?;
        found.extend(faults(&n).into_iter().map(|f| format!("{name} at 390 px: {f}")));
    }
    Ok(found)
}

/// How far the page runs wider than the window: the document, or what scrolls inside `.main`.
const PAGE_OVER: &str = "(() => { const m = document.querySelector('.main'); return Math.max(document.documentElement.scrollWidth - innerWidth, m ? m.scrollWidth - m.clientWidth : 0); })()";

/// Issue #1324: Articles and Activity at 390 px, with their pictures. Their cards hold long titles that wrap by design, so the rules of the
/// wide table (`COLUMNS`) and of the narrow Users cards (`CARDS`) do not apply; the page must not run wider than the window.
pub async fn phone_pages(a: &Admin) -> Result<Vec<String>, String> {
    let mut found = vec![];
    for (path, name) in [("/admin/content/articles", "articles"), ("/admin/activity", "activity")] {
        open(a, (path, name), (390, 844), false).await?;
        // `.main` scrolls by itself (`overflow: auto`), so a page that is too wide leaves the document as wide as the window: both are read.
        let over: f64 = a.eval(PAGE_OVER).await?;
        if over > 1.0 {
            found.push(format!("{name} at 390 px: the page is {over:.0} px wider than the window"));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Numbers {
        Numbers { ids: vec!["1".into(), "2".into()], buttons: vec![100.0, 100.0], ..Numbers::default() }
    }

    // The closest test is `each_rule_fails_on_its_own_bad_number` of `look_1169` (the library button, the title of the tokens); the list rules
    // are a module of their own, so they have their own numbers.
    #[test]
    fn each_rule_of_the_lists_fails_on_its_own_bad_number() {
        assert!(faults(&good()).is_empty());
        let bad = [
            Numbers { search_free: 300.0, ..good() },
            Numbers { search_height: 36.0, switch_height: 44.0, ..good() },
            Numbers { misaligned: vec!["ID".into()], ..good() },
            Numbers { ids: vec!["7".into(), "4".into()], ..good() },
            Numbers { ids: vec!["1".into(), "1".into()], ..good() },
            Numbers { days_below: true, ..good() },
            Numbers { cut_cells: vec!["Admin Us".into()], ..good() },
            Numbers { eye_bad: "30 x 30 px".into(), ..good() },
            Numbers { toggle_low: 30.0, ..good() },
            Numbers { buttons: vec![120.0, 90.0], ..good() },
        ];
        for n in &bad {
            assert_eq!(faults(n).len(), 1, "{n:?}");
        }
    }
}
