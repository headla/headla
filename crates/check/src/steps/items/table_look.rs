//! What the review of issue #248 measured on the list of articles and its Columns menu, as checks the `table` step runs on its pictures
//! (`table_resize::pictures`): each answers the faults it finds, joined, or an empty text.

use crate::must_measure::nothing;

/// The box of what a cell shows (its text and elements, not the link laid over the row, not the name a phone writes before it).
const BOX: &str = "const box = c => { let l = 1e9, t = 1e9, r = -1e9, b = -1e9; \
    for (const n of c.childNodes) { let q; \
      if (n.nodeType === 3) { if (!n.textContent.trim()) continue; const g = document.createRange(); g.selectNodeContents(n); q = g.getBoundingClientRect(); } \
      else if (n.nodeType === 1 && !n.classList.contains('dt-row-link')) q = n.getBoundingClientRect(); else continue; \
      if (!q.width) continue; l = Math.min(l, q.left); t = Math.min(t, q.top); r = Math.max(r, q.right); b = Math.max(b, q.bottom); } \
    return r < l ? null : { l, t, r, b }; }; \
    const values = row => [...row.children].filter(c => c.classList.contains('dt-cell') && !c.matches('.dt-select, .dt-preview, .dt-filler'));";

/// What the two scripts below answer for a page with no row at all (issue #1245).
const NO_ROWS: &str = nothing!("the table look check", "list rows");

/// A wide window: the last column ends where the row's buttons start (no empty track before them), every column with a heading has an
/// edge, every value ends at least 11 px before its column's edge, and a hyphen in a text cell is as wide as in plain text.
pub(crate) fn wide_faults() -> String {
    format!(
        "(() => {{ {BOX} const out = []; const rows = [...document.querySelectorAll('[data-testid=item-row]')]; if (!rows.length) return '{NO_ROWS}'; \
        const first = values(rows[0]); const last = first[first.length - 1].getBoundingClientRect(); \
        const end = rows[0].querySelector('.dt-preview'); const edge = end ? end.getBoundingClientRect().left : rows[0].getBoundingClientRect().right; \
        if (Math.abs(edge - last.right) > 1) out.push('the last column ends ' + Math.round(edge - last.right) + 'px before the end of the row'); \
        const bare = [...document.querySelectorAll('.dt-head-row > .dt-th')].filter(h => h.innerText.trim() && !h.querySelector('.dt-handle')); \
        if (bare.length) out.push('no edge on ' + bare.map(h => h.dataset.testid).join(' ')); \
        let tight = ''; for (const row of rows) for (const c of values(row)) {{ const q = box(c); if (!q) continue; \
          const room = c.getBoundingClientRect().right - q.r; if (room < 11 && !tight) tight = c.id.split('-').pop() + ' ' + Math.round(room) + 'px'; }} \
        if (tight) out.push('a value ends too near its edge: ' + tight); \
        const text = [...document.querySelectorAll('[data-testid=item-row] .dt-cell:not(.numeric) span')].find(s => s.textContent.includes('-')); \
        if (text) {{ const probe = s => {{ const p = document.createElement('span'); p.textContent = '-'; p.style.cssText = s; text.appendChild(p); \
          const w = p.getBoundingClientRect().width; p.remove(); return w; }}; \
          const shown = probe(''), plain = probe('font-variant-numeric:normal;font-feature-settings:normal;letter-spacing:normal'); \
          if (shown > plain + 0.5) out.push('a hyphen is ' + shown.toFixed(1) + 'px wide in a cell, ' + plain.toFixed(1) + 'px in plain text'); }} \
        return out.join('; '); }})()"
    )
}

/// The one rule for the preview (eye) button of a phone row (issue #1221, which replaces the "centre of the card" rule of #764), for every
/// list: the button and the select box stand on the card's first line, their centres within 2 px of each other and of the first value's
/// centre (the second form #764 allowed), both inside that line, and no value's box meets the button's box (every later line runs on to
/// the card's edge). `table` runs it on the articles (with select boxes), `role-content` on the author's read-only list (without). The
/// `activity` rows (`.phone-stack`) keep their own layout (second lines under the first, the button over both) and the old rule: centred
/// on the card's height within 2 px. One text, so the steps cannot want different things.
pub(crate) const EYE_FAULTS: &str = concat!("(() => { const rows = [...document.querySelectorAll('[data-testid=item-row], [data-testid=activity-row]')]; \
    if (!rows.length) return '", nothing!("the preview button rule", "list rows"), "'; return rows.map((row) => { \
    const r = row.getBoundingClientRect(), b = row.querySelector('[data-testid=row-preview]')?.getBoundingClientRect(), s = row.querySelector('.dt-check')?.getBoundingClientRect(); \
    if (!b) return 'a row without its eye button'; \
    const mid = b.top + b.height / 2, out = []; \
    if (b.top < r.top || b.bottom > r.bottom) out.push('the button reaches out of the card'); \
    if (s && Math.abs(mid - (s.top + s.height / 2)) > 2) out.push(Math.round(mid - (s.top + s.height / 2)) + ' px off the centre of the select box'); \
    if (row.querySelector('.phone-stack')) { const off = mid - (r.top + r.height / 2); \
      if (Math.abs(off) > 2) out.push(Math.round(off) + ' px off the centre of the card (it is ' + Math.round(r.height) + ' px high)'); \
      return out.length ? 'the preview button: ' + out.join(', ') : ''; } \
    const cells = [...row.children].filter(c => c.classList.contains('dt-cell') && !c.matches('.dt-select, .dt-preview, .dt-filler') && c.getClientRects().length); \
    const f = cells[0]?.getBoundingClientRect(); \
    if (f) { const off = mid - (f.top + f.height / 2); if (Math.abs(off) > 2) out.push(Math.round(off) + ' px off the centre of the first line'); \
      if (mid < f.top || mid > f.bottom) out.push('the button is not in the first line'); } \
    const meets = cells.filter(c => { const q = c.getBoundingClientRect(); return q.left < b.right - 0.5 && q.right > b.left + 0.5 && q.top < b.bottom - 0.5 && q.bottom > b.top + 0.5; }); \
    if (meets.length) out.push('the box of a value meets the button: ' + meets.map(c => c.id.split('-').pop()).join(' ')); \
    return out.length ? 'the preview button: ' + out.join(', ') : ''; \
  }).filter(Boolean).join('; '); })()");

/// Runs `EYE_FAULTS` at 390 px on the list at `path` (it is ready when `ready` shows) and puts the window back at 1280 x 800: the one
/// step every list calls, so each list is measured by the same code (issue #563).
pub(crate) async fn eye_rule(a: &crate::driver::Admin, path: &str, ready: &str, what: &str) -> Result<(), String> {
    a.resize(390, 844).await?;
    a.wait_until("the layout", "window.innerWidth === 390").await?;
    a.goto(path).await?;
    a.wait(ready).await?;
    // The notice may stand before the rows are drawn: wait for the rows, so the rule measures some (issue #1245).
    a.wait("[data-testid=item-row], [data-testid=activity-row]").await?;
    a.settled().await?;
    let off: String = a.eval(EYE_FAULTS).await?;
    a.resize(1280, 800).await?;
    if off.is_empty() {
        return Ok(());
    }
    Err(format!("{what} at 390 px breaks the one rule for the preview button: {off}"))
}

/// A phone: every value has its column's name, the values share one left edge and are the same distance apart, the select box and the
/// preview button sit as `EYE_FAULTS` says in every row, no row is cut off under the footer, the page does not scroll sideways, and the Columns
/// button keeps its word as Filter does.
pub(crate) fn phone_faults() -> String {
    format!(
        "(() => {{ {BOX} const out = []; const row = document.querySelector('[data-testid=item-row]'); if (!row) return '{NO_ROWS}'; \
        const cells = values(row); const unnamed = cells.filter(c => !(getComputedStyle(c, '::before').content || '').replace(/[\"']/g, '').trim()); \
        if (unnamed.length) out.push('values without their name: ' + unnamed.map(c => c.id.split('-').pop()).join(' ')); \
        const boxes = cells.map(box).filter(Boolean); const lefts = boxes.map(q => q.l); \
        if (Math.max(...lefts) - Math.min(...lefts) > 1) out.push('values start at ' + lefts.map(Math.round).join(', ')); \
        const gaps = boxes.slice(2).map((q, i) => q.t - boxes[i + 1].b); /* the first line is the 44 px line of the box and the button (issue #1221) */ \
        if (gaps.length && Math.max(...gaps) - Math.min(...gaps) > 6) out.push('gaps between values ' + gaps.map(Math.round).join(', ') + ' (lines ' + getComputedStyle(row).gridTemplateRows + ')'); \
        const head = document.querySelector('.dt-head-row'), hr = head.getBoundingClientRect(); \
        const lined = x => [...head.children, head].some(e => {{ const q = e.getBoundingClientRect(); return parseFloat(getComputedStyle(e).borderBottomWidth) > 0 && q.left <= x && q.right >= x && Math.abs(q.bottom - hr.bottom) < 2; }}); \
        const gap = [0.25, 0.5, 0.75].map(f => hr.left + hr.width * f).filter(x => !lined(x)); \
        if (gap.length) out.push('the header line stops at ' + gap.map(Math.round).join(', ')); \
        const eye = {EYE_FAULTS}; if (eye) out.push(eye); \
        const fb = document.querySelector('.dt-toolbar .filter-toggle'), cb = document.querySelector('[data-testid=columns-menu]'); \
        if (fb && cb) {{ const f = fb.getBoundingClientRect(), c = cb.getBoundingClientRect(); \
          if (Math.abs(f.top - c.top) > 1 || Math.abs(f.width - c.width) > 1) out.push('the Filter and Columns buttons are not one row of equal halves (' + Math.round(f.width) + ' and ' + Math.round(c.width) + ' px wide)'); }} \
        const foot = document.querySelector('[data-testid=table-card] .dt-footer').getBoundingClientRect(); \
        const cut = [...document.querySelectorAll('[data-testid=item-row]')].filter(r => r.getBoundingClientRect().bottom > foot.top + 1).length; \
        const s = document.querySelector('[data-testid=table-card] .dt-scroll'); \
        if (cut || s.scrollHeight > s.clientHeight + 1) out.push(cut + ' rows under the footer'); \
        if (document.documentElement.scrollWidth > innerWidth + 1) out.push('the page scrolls sideways'); \
        const word = document.querySelector('[data-testid=columns-menu] .btn-label'); \
        if (!word || !word.getBoundingClientRect().width) out.push('the Columns button has no word'); \
        return out.join('; '); }})()"
    )
}

/// The open Columns menu: the whole list shows, the names of the groups stand over their buttons, a disabled button has the admin's
/// disabled look (an enabled one's outline, half strength) and, on a phone, the sheet has a title and a 44 px close button, and Reset
/// and Done are as wide as each other, 20 px or more above the bottom edge.
pub(super) const MENU_FAULTS: &str = "(() => { const out = []; const pop = document.querySelector('[data-testid=columns-popover]'); \
    const list = pop.querySelector('[data-testid=columns-list]'); \
    if (list.scrollHeight > list.clientHeight + 1) out.push('the list scrolls: ' + list.clientHeight + ' of ' + list.scrollHeight + 'px show'); \
    const item = pop.querySelector('.dt-menu-item'); \
    for (const g of ['pin', 'order', 'width']) { const h = pop.querySelector('[data-testid=columns-heads] .dt-group-' + g), b = item.querySelector('.dt-group-' + g); \
      if (b && !b.getClientRects().length) continue; /* a stacked list has no widths to change (issue #513) */ \
      if (!h || !b || !h.innerText.trim()) { out.push('no name over the ' + g + ' buttons'); continue; } \
      const hr = h.getBoundingClientRect(), br = b.getBoundingClientRect(); \
      if (Math.abs(hr.left + hr.width / 2 - br.left - br.width / 2) > 1) out.push('the ' + g + ' name is not over its buttons'); } \
    const off = pop.querySelector('.dt-mini:disabled'), on = pop.querySelector('.dt-mini:not(:disabled):not(.on)'); \
    if (off && on) { const a = getComputedStyle(off), b = getComputedStyle(on); \
      if (a.borderTopColor !== b.borderTopColor || Math.abs(parseFloat(a.opacity) - 0.55) > 0.01 || a.cursor !== 'not-allowed') out.push('a disabled button looks like ' + a.borderTopColor + ' at ' + a.opacity); } \
    const over = [...pop.querySelectorAll('.dt-mini')].filter(b => b.getClientRects().length).filter(b => { const q = b.getBoundingClientRect(); const top = document.elementFromPoint(q.left + q.width / 2, q.top + q.height / 2); return !top || !pop.contains(top); }); \
    if (over.length) out.push(over.length + ' buttons of the menu are under something else, the first ' + over[0].dataset.testid); \
    const wrapped = [...pop.querySelectorAll('.dt-menu-item .cb-label')].filter(l => l.getClientRects().length > 1 || l.getBoundingClientRect().height > parseFloat(getComputedStyle(l).lineHeight || '0') * 1.5); \
    if (wrapped.length) out.push('column names on two lines: ' + wrapped.map(l => l.textContent).join(', ')); \
    if (innerWidth <= 600) { const close = pop.querySelector('[data-testid=columns-close]')?.getBoundingClientRect(); \
      if (!close || close.width < 44 || close.height < 44) out.push('the sheet has no 44px close button'); \
      if (parseFloat(getComputedStyle(pop.querySelector('[data-testid=columns-title]')).fontSize) < 16) out.push('the sheet has no title'); \
      const r = pop.querySelector('[data-testid=columns-reset]').getBoundingClientRect(), d = pop.querySelector('[data-testid=columns-done]').getBoundingClientRect(); \
      if (Math.abs(r.width - d.width) > 1) out.push('Reset is ' + Math.round(r.width) + 'px, Done ' + Math.round(d.width) + 'px'); \
      if (innerHeight - d.bottom < 20) out.push('Done is ' + Math.round(innerHeight - d.bottom) + 'px above the bottom edge'); } \
    return out.join('; '); })()";

/// What is wrong with the buttons and names of the Columns menu (issue #489), on every table, at every width: a row with no name, an
/// icon more than 1 px off the centre of its button, buttons of the three groups that differ in height or icon size, a group not
/// under its heading (2 px), a native `title` (its tooltip opens over the row below and hides its buttons).
pub(super) const MENU_LOOK_FAULTS: &str = "(() => { const out = []; const pop = document.querySelector('[data-testid=columns-popover]'); if (!pop) return 'no menu'; \
    const rows = [...pop.querySelectorAll('.dt-menu-item')]; \
    if (rows.some(r => !r.innerText.trim())) out.push('a row with no name'); \
    const minis = [...pop.querySelectorAll('.dt-mini')].filter(b => b.getClientRects().length); \
    const off = minis.map(b => { const s = b.querySelector('svg'); if (!s) return 1e9; const q = b.getBoundingClientRect(); \
      let l = 1e9, t = 1e9, r = -1e9, d = -1e9; for (const p of s.querySelectorAll('path, circle, rect, line, polyline, polygon, ellipse')) { const i = p.getBoundingClientRect(); \
        if (!i.width && !i.height) continue; l = Math.min(l, i.left); t = Math.min(t, i.top); r = Math.max(r, i.right); d = Math.max(d, i.bottom); } \
      if (r < l) return 1e9; return Math.max(Math.abs(q.left + q.width / 2 - (l + r) / 2), Math.abs(q.top + q.height / 2 - (t + d) / 2)); }); \
    const worst = Math.max(0, ...off); if (worst > 1) out.push('an icon is ' + worst.toFixed(1) + 'px off the centre of its button (the drawn shape)'); \
    const sizes = new Set(minis.map(b => Math.round(b.getBoundingClientRect().height) + 'x' + Math.round(b.querySelector('svg')?.getBoundingClientRect().width || 0))); \
    if (sizes.size > 1) out.push('buttons differ in height or icon size: ' + [...sizes].join(' ')); \
    if (minis.some(b => b.hasAttribute('title'))) out.push('a button has a native tooltip, which covers the row below'); \
    const mid = e => { const q = e.getBoundingClientRect(); return q.left + q.width / 2; }; \
    const row = rows[0]; if (row) for (const g of ['pin', 'order', 'width']) { const h = pop.querySelector('.dt-menu-heads .dt-group-' + g), b = row.querySelector('.dt-group-' + g); \
      if (h && b && Math.abs(mid(h) - mid(b)) > 2) out.push(g + ' is not under its heading'); } \
    return out.join(', '); })()";
