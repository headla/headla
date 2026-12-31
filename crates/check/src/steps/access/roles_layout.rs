//! What the design review of issue #106 measured on the roles pages, so it cannot come back: the four buttons of a row of the Access
//! table are one width, on a desktop and in a card on a phone; a single item has no Add and Delete cells; "No" is a box; the tabs of a role are four
//! equal ones from edge to edge on a phone; the menu of the header is on the row of the title; the page that is open is in view in the row of the
//! hub; the title of the roles list is on one line with the buttons under it; and the text of the buttons and the radio buttons of the panel is
//! drawn as the text of the page is (the same text rendering and letter spacing).

use crate::driver::Admin;
use serde::Deserialize;

/// The widths of the four buttons of the Articles row, the cells a single item has, the border of a No box, and the text rendering of the panel.
const TABLE: &str = "(() => { const q = s => document.querySelector(s); const w = p => Math.round(q('[data-testid=grant-articles-' + p + ']').getBoundingClientRect().width); \
    const no = q('.level-btn.level-no'); const body = getComputedStyle(document.body); \
    return { widths: ['select', 'insert', 'update', 'delete'].map(w), single: document.querySelectorAll('[data-testid=grant-site_settings-insert], [data-testid=grant-site_settings-delete]').length, \
      single_cells: document.querySelectorAll('[data-testid=grant-row-site_settings] td.cell:not(.na)').length, \
      no_box: !!no && no.getBoundingClientRect().width > 40 && getComputedStyle(no).borderTopWidth !== '0px' && getComputedStyle(no).borderTopStyle !== 'none', \
      body_rendering: body.textRendering }; })()";

/// The text rendering and the letter spacing of the buttons and the radio labels of the panel, against the page's.
const PANEL: &str = "(() => { const body = getComputedStyle(document.body); \
    return ['[data-testid=panel-cancel]', '[data-testid=panel-remove]', '[data-testid=panel-items-rule-add]', '[data-testid=access-panel] .rd-label'].filter(s => document.querySelector(s)) \
      .filter(s => { const c = getComputedStyle(document.querySelector(s)); return c.textRendering !== body.textRendering || c.letterSpacing !== body.letterSpacing; }); })()";

/// On a phone: the tabs, the menu of the header and the select of the hub.
const PHONE: &str = "(() => { const q = s => document.querySelector(s); const r = e => e.getBoundingClientRect(); \
    const els = [...document.querySelectorAll('[role=tablist] [role=tab]')]; const tabs = els.map(r); const list = r(q('[role=tablist]')); const card = r(q('[data-testid=grant-row-articles]')); \
    const title = r(q('[data-testid=page-title]')); const menu = r(q('[data-testid=page-menu]')); const pick = q('[data-testid=hub-pick]'); const c = pick ? r(pick) : null; \
    return { cut: els.filter(e => e.scrollWidth > e.clientWidth + 1).length, tabs: tabs.map(t => Math.round(t.width)), tops: tabs.map(t => Math.round(t.top)), list_left: Math.round(list.left), list_right: Math.round(list.right), \
      card_left: Math.round(card.left), card_right: Math.round(card.right), menu_gap: Math.round(Math.abs((menu.top + menu.height / 2) - (title.top + title.height / 2))), \
      menu_right: Math.round(Math.max(...[...q('.page-head .page-actions').children].map(e => r(e).right))), content_right: Math.round(card.right), pick_shows: !!c && c.height > 0 && c.left >= 0 && c.right <= innerWidth && pick.textContent.includes('Roles & permissions'), \
      outside: tabs.filter(t => t.left < list.left - 1 || t.right > list.right + 1).length, widths: ['select', 'insert', 'update', 'delete'].map(p => Math.round(q('[data-testid=grant-articles-' + p + ']').getBoundingClientRect().width)) }; })()";

/// The look of a row of tabs (`{row}` is its selector, `{on}` the chosen tab inside it): one shared tab component (issue #341), no grey
/// track and no pill, the chosen tab underlined. True when the row looks so.
pub fn tab_look(row: &str, on: &str) -> String {
    format!("(() => {{ const l = document.querySelector('{row}'); const t = l && l.querySelector('{on}'); if (!t) return false; const c = getComputedStyle(t); \
      const clear = v => v === 'rgba(0, 0, 0, 0)' || v === 'transparent'; \
      const u = getComputedStyle(t, '::after'); \
      return clear(getComputedStyle(l).backgroundColor) && clear(c.backgroundColor) && c.boxShadow === 'none' && u.height === '2px' && !clear(u.backgroundColor); }})()")
}

#[derive(Deserialize)]
struct Table {
    widths: Vec<i64>,
    single: usize,
    single_cells: usize,
    no_box: bool,
    body_rendering: String,
}

#[derive(Deserialize)]
struct Phone {
    /// Tabs whose words do not fit them.
    cut: usize,
    tabs: Vec<i64>,
    tops: Vec<i64>,
    list_left: i64,
    list_right: i64,
    card_left: i64,
    card_right: i64,
    menu_gap: i64,
    menu_right: i64,
    content_right: i64,
    /// The select of the hub shows the page that is open (issue #342: a select in place of a row that scrolled).
    pick_shows: bool,
    /// Tabs that lie past an edge of their row (issue #342: "Details" was cut at the right edge).
    outside: usize,
    widths: Vec<i64>,
}

fn same(list: &[i64], tolerance: i64) -> bool {
    list.windows(2).all(|w| (w[0] - w[1]).abs() <= tolerance)
}

/// The Access table of the role that is open (the Articles row has all four buttons), then the panel of a cell.
pub(super) async fn desktop(a: &Admin) -> Result<String, String> {
    if !a.eval::<bool>(&tab_look("[role=tablist]", "[aria-selected=true]")).await? {
        return Err("the tabs of a role are not the shared row of tabs (underlined, no track)".into());
    }
    let t: Table = a.eval(TABLE).await?;
    if !same(&t.widths, 1) || t.single != 0 || t.single_cells != 2 || !t.no_box {
        return Err(format!(
            "the Access table: the four buttons are {:?} px wide, a single item has {} Add or Delete cells and {} cells in all, a No box {}",
            t.widths, t.single, t.single_cells, t.no_box
        ));
    }
    a.click("[data-testid=grant-articles-update]").await?;
    a.click("[data-testid=level-articles-update-some]").await?;
    a.wait("[data-testid=access-panel]").await?;
    let off: Vec<String> = a.eval(PANEL).await?;
    a.click("[data-testid=panel-cancel]").await?;
    if !off.is_empty() {
        return Err(format!("the text of {off:?} in the panel is not drawn as the text of the page ({})", t.body_rendering));
    }
    let panel = super::role_panel::check(a).await?;
    Ok(format!("the four buttons of a row are {}px wide each, a single item has no Add and Delete cells, a No cell is a box, and the buttons and radio buttons of the panel draw their text as the page does ({}); {panel}", t.widths[0], t.body_rendering))
}

/// The same role on a phone, in cards.
pub(super) async fn phone(a: &Admin) -> Result<String, String> {
    let p: Phone = a.eval(PHONE).await?;
    // The four tabs are on one row, each as wide as its words with room on both sides, none cut (issue #341: equal tabs squeezed
    // "Permissions" to 5 px of padding).
    let equal_tabs = p.tabs.len() == 4 && p.cut == 0 && p.outside == 0 && p.tabs.iter().all(|w| *w >= 60) && same(&p.tops, 1);
    let edges = (p.list_left - p.card_left).abs() <= 2 && (p.list_right - p.card_right).abs() <= 2;
    if !equal_tabs || !edges || !same(&p.widths, 1) || p.menu_gap > 24 || (p.menu_right - p.content_right).abs() > 3 || !p.pick_shows {
        return Err(format!(
            "on a phone: tabs {:?} ({} cut, {} past the row's edges) at {:?}, the tab bar {}-{} against the cards {}-{}, the four buttons {:?}, the menu {}px off the line of the title and the right edge of the header's buttons (the menu, then the panel button) {} against {}, the select of the hub shows the page {}",
            p.tabs, p.cut, p.outside, p.tops, p.list_left, p.list_right, p.card_left, p.card_right, p.widths, p.menu_gap, p.menu_right, p.content_right, p.pick_shows
        ));
    }
    Ok(format!("on a phone the four tabs fit their words on one row (the first {}px), from edge to edge of the cards, the four buttons of a card are {}px wide, the menu of the header is on the row of the title at the right, and the select of the hub names the page", p.tabs[0], p.widths[0]))
}

/// The roles list on a phone: the title on one line, the buttons in the row under it.
pub(super) async fn list_title(a: &Admin) -> Result<(), String> {
    let t: Vec<f64> = a
        .eval("(() => { const r = s => document.querySelector(s).getBoundingClientRect(); const t = r('[data-testid=page-title]'); const l = parseFloat(getComputedStyle(document.querySelector('[data-testid=page-title]')).lineHeight) || 30; return [t.height / l, r('[data-testid=new-role]').top - t.bottom]; })()")
        .await?;
    if t.first().copied().unwrap_or(9.0) > 1.3 || t.get(1).copied().unwrap_or(-1.0) < 0.0 {
        return Err(format!("the title of the roles list takes {:?} lines and the buttons are {:?}px under it", t.first(), t.get(1)));
    }
    Ok(())
}

/// How many lines a text takes and how many words its last line holds (issue #679: "in" alone under "Visitors who are not signed").
/// Each word is measured with a range, so a wrapped line is seen as the browser drew it.
fn lines_of(selector: &str) -> String {
    format!(
        "(() => {{ const e = document.querySelector('{selector}'); if (!e) return null; const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); const rows = new Map(); let end = 0; \
        for (let n = w.nextNode(); n; n = w.nextNode()) {{ for (const m of n.data.matchAll(/\\S+/g)) {{ const r = document.createRange(); r.setStart(n, m.index); r.setEnd(n, m.index + m[0].length); \
          const b = r.getClientRects()[0]; if (!b) continue; const t = Math.round(b.top); const row = rows.get(t) || {{ words: 0, left: b.left, right: b.right }}; \
          row.words += 1; row.left = Math.min(row.left, b.left); row.right = Math.max(row.right, b.right); rows.set(t, row); end = t; }} }} \
        if (rows.size === 0) return null; const all = [...rows.values()]; const width = r => r.right - r.left; return {{ lines: all.length, last: rows.get(end).words, last_width: width(rows.get(end)), widest: Math.max(...all.map(width)) }}; }})()"
    )
}

/// The built-in note fills the content width of its card (issue #740: a `72ch` cap left a third of a wide card empty).
const NOTE_FULL_WIDTH: &str = "(() => { const e = document.querySelector('[data-testid=role-details] > .description'); if (!e) return false; const p = e.parentElement; const c = getComputedStyle(p); \
    return e.getBoundingClientRect().width >= p.clientWidth - parseFloat(c.paddingLeft) - parseFloat(c.paddingRight) - 1; })()";

#[derive(Deserialize)]
struct Lines {
    lines: usize,
    /// Words on the last line, and the width of that line against the widest line of the text.
    last: usize,
    last_width: f64,
    widest: f64,
}

impl Lines {
    /// A text of several lines ends on a lone word (issue #679: "in" alone under "Visitors who are not signed"), or, when `by_width` is set
    /// (the note of the Details tab only), on a line under two fifths of the widest one (issue #679: "be changed." under a first line that
    /// fills the card). The header description is only held to the lone-word rule: it sits beside the buttons and is balanced by the page.
    fn ends_short(&self, by_width: bool) -> bool {
        self.lines > 1 && (self.last < 2 || (by_width && self.last_width < self.widest * 0.4))
    }
}

/// The Anonymous role at the width of the window (`width`, for the name of the picture): its header description and the note of its Details tab end on a line of more than one word that is not far shorter than the widest.
async fn lone_words_at(a: &Admin, width: u32) -> Result<String, String> {
    a.goto("/admin/roles/018f0000-0000-7000-8000-000000000001").await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.settled().await?;
    let head: Option<Lines> = a.eval(&lines_of("[data-testid=action-bar] .subtitle")).await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-details] .description").await?;
    a.settled().await?;
    let note: Option<Lines> = a.eval(&lines_of("[data-testid=role-details] > .description")).await?;
    let full: bool = a.eval(NOTE_FULL_WIDTH).await?;
    if let Some(file) = crate::env::review_shot(&format!("anonymous-details-light-{width}")) {
        a.screenshot(&file).await?;
    }
    judge(head, note, full, width)
}

/// The verdict on the two measured texts (`None`: the element held no words, which the script gives as `null`).
fn judge(head: Option<Lines>, note: Option<Lines>, full: bool, width: u32) -> Result<String, String> {
    let (Some(head), Some(note)) = (head, note) else {
        return Err("the Anonymous role shows no header description or no built-in note".into());
    };
    if !full {
        return Err(format!("at {width} px the built-in note of the Details tab does not use the card's full width (a line-length cap is back)"));
    }
    if head.ends_short(false) || note.ends_short(true) {
        return Err(format!(
            "a text ends short: the header description takes {} lines, {} word(s) and {:.0}px of {:.0}px on the last; the built-in note {} lines, {} and {:.0}px of {:.0}px",
            head.lines, head.last, head.last_width, head.widest, note.lines, note.last, note.last_width, note.widest
        ));
    }
    Ok(format!("no text of the Anonymous role ends on a lone word (the header description takes {} lines, the built-in note {})", head.lines, note.lines))
}

/// The Anonymous role on a phone and on a desktop (the window is left at 1440 px).
pub(super) async fn lone_words(a: &Admin) -> Result<String, String> {
    let phone = lone_words_at(a, 390).await?;
    a.resize(1440, 900).await?;
    let wide = lone_words_at(a, 1440).await?;
    Ok(format!("{phone}; at 1440 px {wide}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lines: usize, last: usize, last_width: f64) -> Lines {
        Lines { lines, last, last_width, widest: 100.0 }
    }

    #[test]
    fn the_width_rule_is_for_the_note_only_and_a_lone_word_is_short_for_both() {
        let narrow = lines(2, 3, 30.0);
        assert!(narrow.ends_short(true));
        assert!(!narrow.ends_short(false));
        assert!(lines(2, 1, 90.0).ends_short(false));
        assert!(!lines(1, 1, 10.0).ends_short(true), "one line is never short");
    }

    #[test]
    fn a_text_with_no_words_is_read_as_none_and_gives_the_clear_error() {
        let none: Option<Lines> = serde_json::from_value(serde_json::Value::Null).expect("null is None");
        assert!(none.is_none());
        let some: Option<Lines> = serde_json::from_value(serde_json::json!({ "lines": 1, "last": 4, "last_width": 80.0, "widest": 80.0 })).expect("lines");
        let said = judge(none, some, true, 390).expect_err("no words is an error");
        assert!(said.contains("no header description or no built-in note"), "{said}");
    }
}
