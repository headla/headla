//! The measurements of the step `look-914`: each script returns an empty text when the screen is right, else what is wrong.

/// The head of a list page on a phone: the icon tile stands on the line of the title, nearer to it than to the description (the review of
/// #871 saw it centred between the two).
pub(super) const TILE: &str = "(() => { const t = document.querySelector('.page-head .coll-tile'), h = document.querySelector('[data-testid=page-title]'), s = document.querySelector('.page-head .subtitle'); \
    if (!t || !h) return 'no tile or title'; const mid = e => { const r = e.getBoundingClientRect(); return r.top + r.height / 2; }; \
    if (s && Math.abs(mid(t) - mid(h)) >= Math.abs(mid(t) - mid(s))) return 'the tile is centred at ' + Math.round(mid(t)) + ', nearer the description (' + Math.round(mid(s)) + ') than the title (' + Math.round(mid(h)) + ')'; \
    return ''; })()";

/// The buttons of the data model head carry their words (issue #459, #495), also on a phone.
pub(super) const TRANSFER: &str = "(() => { for (const id of ['model-export', 'model-import']) { const b = document.querySelector(`[data-testid=${id}]`); \
    if (!b) return 'no ' + id; if (!b.innerText.trim() || b.getBoundingClientRect().width < 80) return id + ' shows no words'; } return ''; })()";

/// The avatars of a screen (the header chip and the avatars of a list): round, one frame and one fill. Returns their look, or `no avatar`, or
/// `differ: ...` when two avatars of this screen differ. The caller compares the looks of several screens.
pub(super) const AVATARS: &str = "(() => { const all = [...document.querySelectorAll('.avatar')].filter(e => e.getBoundingClientRect().width > 0); \
    if (!all.length) return 'no avatar'; const look = e => { const s = getComputedStyle(e); return [s.borderTopWidth, s.borderTopStyle, s.borderTopColor, s.backgroundColor, parseFloat(s.borderTopLeftRadius) >= e.getBoundingClientRect().height / 2 - 1].join('|'); }; \
    const first = look(all[0]); const odd = all.find(e => look(e) !== first); return odd ? 'differ: ' + first + ' against ' + look(odd) : first; })()";

/// The tokens table: every header has its sort arrows, no cell cuts its text, and the table does not scroll sideways at 1440 px. A moment
/// is one line with its zone (review 2 of issue #109), so on a wide window Last used and Created wait in the Columns menu (the details show them) and a
/// phone's card names it. The name column is no wider than its longest name or its heading: the room to spare is after the last value (issue #1033).
pub(super) const TOKENS: &str = "(() => { const wide = innerWidth > 600, keys = ['name', 'role', 'prefix', 'status', 'expires'].concat(wide ? [] : ['last_used', 'created']); \
    if (wide && document.querySelector('[data-testid=sort-created], [data-testid=sort-last_used]')) return 'Created or Last used is shown at first on a wide window'; \
    const missing = keys.filter(k => !document.querySelector(`[data-testid=sort-${k}]`)); if (missing.length) return 'no sort arrows on ' + missing.join(', '); \
    const scroll = document.querySelector('.dt-scroll'); \
    if (!scroll) return 'no table'; if (scroll.scrollWidth > scroll.clientWidth + 1) return 'the table scrolls sideways by ' + (scroll.scrollWidth - scroll.clientWidth) + ' px (cells ' + [...document.querySelector('[data-testid=token-row]').querySelectorAll('.dt-cell')].map(c => Math.round(c.getBoundingClientRect().width) + '/' + c.scrollWidth).join(' ') + ', heads ' + [...document.querySelectorAll('[data-testid^=sort-]')].map(b => b.parentElement.getBoundingClientRect().width.toFixed(0) + '/' + b.parentElement.scrollWidth).join(' ') + ', card ' + scroll.clientWidth + ')'; \
    const plain = [...document.querySelectorAll('.dt-cell .moment')].filter(m => getComputedStyle(m).textDecorationLine.includes('underline')); \
    if (plain.length) return plain[0].innerText + ' is underlined: a time has its tooltip and no underline that looks like a link (issue #995)'; \
    const wideOf = e => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect().width; }, head = document.querySelector('[data-testid=th-name]'); \
    const longest = Math.max(124, 24 + Math.max(...[...document.querySelectorAll('[data-testid=token-row] .note-wrap:has(bdi)')].map(wideOf))), room = head.getBoundingClientRect().width - longest; \
    if (wide && room > 4) return 'the name column is ' + Math.round(room) + ' px wider than its longest name'; \
    const cut = [...document.querySelectorAll('.dt-cell, .dt-head-cell')].filter(c => c.scrollWidth > c.clientWidth + 1 || [...c.children].some(k => k.scrollWidth > k.clientWidth + 1)); \
    return cut.length ? 'cut off: ' + cut.slice(0, 3).map(c => c.textContent.trim() + ' (cell ' + c.clientWidth + '/' + c.scrollWidth + ', track ' + getComputedStyle(c.closest('.dt-row') || c.parentElement).gridTemplateColumns + ')').join(' | ') : ''; })()";

/// The dates of the token rows (issue #982): none is wider than the cell or the line that holds it, at any width. The step's own tokens have the last day
/// "Dec 28, 2090" (`on_tokens`) and a last use, so each of those rows must show both (and Created too on a phone's card), and there must be one: the check
/// cannot pass on "Never" cells. Revoked tokens and tokens without a last day that other steps leave behind need no dates; the cut-off is measured on all rows.
pub(super) const TOKEN_DATES: &str = "(() => { const day = /[A-Z][a-z]{2} \\d{1,2}, \\d{4}/, want = innerWidth > 600 ? 1 : 3, rows = [...document.querySelectorAll('[data-testid=token-row]')]; \
    const dates = r => [...r.querySelectorAll('*')].filter(c => day.test(c.textContent) && ![...c.children].some(k => day.test(k.textContent))); \
    const own = rows.filter(r => r.innerText.includes('Dec 28, 2090')); \
    if (!own.length || own.some(r => new Set(dates(r).map(c => c.closest('.dt-cell') || c)).size < want)) return 'no dates in the token rows (want ' + want + ' in each of ' + own.length + ' rows with the last day Dec 28, 2090, of ' + rows.length + ' rows; first row: ' + ((own[0] || rows[0]) ? (own[0] || rows[0]).innerText.replace(/\\s+/g, ' ') : 'none') + ')'; \
    const cut = [...new Set(rows.flatMap(dates).flatMap(c => [c, c.closest('.dt-cell')]).filter(Boolean))].filter(c => c.scrollWidth > c.clientWidth + 1 || c.getBoundingClientRect().right > (c.closest('.dt-scroll') || document.body).getBoundingClientRect().right + 1); \
    return cut.length ? 'cut off: ' + cut.slice(0, 3).map(c => c.textContent.trim() + ' (' + c.clientWidth + '/' + c.scrollWidth + ')').join(' | ') : ''; })()";

/// The names of the token rows, in the order shown.
pub(super) const TOKEN_NAMES: &str = "[...document.querySelectorAll('[data-testid=token-row]')].map(r => r.innerText.split('\\n')[0].trim())";

/// The new article form: fields that start in one grid row (found from the grid's own tracks, not from the fields' tops) have labels on one top edge; the tabs of the body start at the label's edge when they stand under it and follow it when they share its line (#365)
/// and the title box does not clip its text.
pub(super) const FORM: &str = "(() => { const grid = document.querySelector('.item-fields'); if (!grid) return 'no form'; const gs = getComputedStyle(grid), g = grid.getBoundingClientRect(); \
    const tracks = gs.gridTemplateRows.split(' ').map(parseFloat).filter(n => !isNaN(n)), gap = parseFloat(gs.rowGap) || 0; let at = g.top + parseFloat(gs.borderTopWidth) + parseFloat(gs.paddingTop); const starts = tracks.map(h => { const t = at; at += h + gap; return t; }); \
    const rowOf = f => { const top = f.getBoundingClientRect().top - Math.min(0, parseFloat(getComputedStyle(f).marginTop)) + 1; let k = 0; starts.forEach((s, i) => { if (s <= top) k = i; }); return k; }; \
    const rows = {}; for (const f of grid.children) { const l = f.querySelector('label,.label'); if (l) (rows[rowOf(f)] ??= []).push([l.textContent.trim(), l.getBoundingClientRect().top, f.getBoundingClientRect().left]); } \
    for (const r of Object.values(rows)) { const side = r.filter(x => r.some(y => y !== x && Math.abs(y[2] - x[2]) > 40)); const tops = side.map(x => x[1]); \
      if (tops.length > 1 && Math.max(...tops) - Math.min(...tops) > 1) return 'labels of one row stand at different heights: ' + side.map(x => x[0] + ' ' + Math.round(x[1])).join(', '); } \
    const body = [...document.querySelectorAll('.item-fields > *')].find(f => f.querySelector('.tab-row')); const tabs = body?.querySelector('.tab-row'), lab = body?.querySelector('label,.label'); \
    if (!tabs || !lab) return 'no body tabs'; const tr = tabs.getBoundingClientRect(), lr = lab.getBoundingClientRect(); if (tr.top >= lr.bottom - 1 ? Math.abs(tr.left - lr.left) > 1 : tr.left < lr.right) return 'the tabs of the body start ' + Math.round(tr.left - lr.left) + ' px from its label (under it they start at its edge, on its line they follow it)'; \
    const first = tabs.querySelector('.tab-btn'); if (first && first.getBoundingClientRect().left - tabs.getBoundingClientRect().left > 1) return 'the first tab starts ' + Math.round(first.getBoundingClientRect().left - tabs.getBoundingClientRect().left) + ' px in from the label'; \
    const title = document.querySelector('.item-fields input.input'); if (!title) return 'no title box'; \
    const was = title.value; title.value = 'A very long title that goes on and on '.repeat(6); const look = getComputedStyle(title); \
    const bad = look.textOverflow !== 'ellipsis' || title.scrollWidth <= title.clientWidth; const css = look.textOverflow; title.value = was; \
    if (bad) return 'a title longer than its box does not end in an ellipsis (text-overflow: ' + css + ')'; \
    const named = n => [...document.querySelectorAll('.item-fields > *')].find(f => (f.querySelector('label,.label')?.textContent || '').trim().startsWith(n)); \
    const views = named('Views')?.querySelector('input'), featured = named('Featured')?.querySelector('[role=switch], [role=checkbox], .switch-track, input[type=checkbox]'); \
    if (views && featured && Math.abs(views.getBoundingClientRect().top + views.getBoundingClientRect().height / 2 - featured.getBoundingClientRect().top - featured.getBoundingClientRect().height / 2) > 2) \
      return 'the Featured toggle is centred at ' + Math.round(featured.getBoundingClientRect().top + featured.getBoundingClientRect().height / 2) + ', the Views box at ' + Math.round(views.getBoundingClientRect().top + views.getBoundingClientRect().height / 2); \
    const lay = document.querySelector('.item-layout.has-rail'); if (lay) { const [m, d] = [...lay.children].map(c => c.getBoundingClientRect()); \
      if (m && d && Math.abs(m.top - d.top) < 2 && Math.abs(m.height - d.height) > 1) return 'the writing card is ' + Math.round(m.height) + ' px high and the details card beside it ' + Math.round(d.height) + ' px'; } \
    const rv = [...document.querySelectorAll('.read-value-text')].find(e => parseFloat(getComputedStyle(e).borderTopWidth) < 1); if (rv) return 'a value that is only read has no box: ' + rv.innerText; \
    return ''; })()";

/// The head of the tokens page on a phone: the panel toggle shares the row of the title, above the labelled buttons (the review of #871 saw it
/// drop to a second row).
pub(super) const TOGGLE: &str = "(() => { const r = s => document.querySelector(s)?.getBoundingClientRect(); const t = r('[data-testid=toggle-aside]'), h = r('[data-testid=page-title]'), b = r('[data-testid=new-token]'); \
    if (!t || !h) return 'no panel toggle or title'; const mid = t.top + t.height / 2; \
    if (mid < h.top - 12 || mid > h.bottom + 12) return 'the panel toggle is centred at ' + Math.round(mid) + ', the title stands at ' + Math.round(h.top) + ' to ' + Math.round(h.bottom); \
    if (b && t.bottom > b.top + 1) return 'the panel toggle ends at ' + Math.round(t.bottom) + ', below the top of the buttons (' + Math.round(b.top) + ')'; \
    return t.right > innerWidth || t.left < 0 ? 'the panel toggle is outside the window' : ''; })()";

/// The cards of the users list on a phone (review 2 of issue #109): every value, the Last sign-in moment too, starts at one left edge
/// beside its label, and the moment's day and clock each stay whole.
pub(super) const USER_CARDS: &str = "(() => { const rows = [...document.querySelectorAll('[data-testid=user-row]')]; if (!rows.length) return 'no user row'; let email = false, moment = false; \
    for (const r of rows) { const vals = [...r.querySelectorAll('.dt-cell:not(.dt-select):not(.dt-preview):not(.dt-filler) > *')].filter(e => e.getBoundingClientRect().width > 0 && getComputedStyle(e).position !== 'absolute' && e === [...e.parentElement.children].find(k => getComputedStyle(k).position !== 'absolute')); \
      const lefts = vals.map(e => Math.round(e.getBoundingClientRect().left)); if (Math.max(...lefts) - Math.min(...lefts) > 1) return 'the values of a card start at ' + lefts.join(', '); \
      const halves = [...r.querySelectorAll('.moment-half')]; if (halves.some(h => h.getClientRects().length > 1)) return 'a half of a moment breaks: ' + halves.map(h => h.innerText).join(' | '); \
      const lines = [...r.querySelectorAll('.dt-cell:not(.dt-select):not(.dt-preview):not(.dt-filler)')].filter(c => c.getClientRects().length); \
      for (const [i, c] of lines.entries()) { const v = [...c.children].find(k => k.getClientRects().length && getComputedStyle(k).position !== 'absolute'); if (!v) continue; \
        const q = document.createRange(); q.selectNodeContents(v); const rows = new Set([...q.getClientRects()].map(x => Math.round(x.top))); \
        const text = v.innerText.trim(), isEmail = /^(?=.{18}$)[^\\s@]+@\\S+$/.test(text), isMoment = /\\d{4} at /.test(text); email ||= isEmail; moment ||= isMoment; \
        if (rows.size > 1 && (isEmail || isMoment)) return 'the moment or the 18-letter email of a card breaks into ' + rows.size + ' lines: ' + text; \
        const room = c.getBoundingClientRect().right - v.getBoundingClientRect().left; \
        if (i > 0 && room < 190) return 'the value of line ' + (i + 1) + ' has ' + Math.round(room) + ' px (' + text + '), 190 px or more is wanted'; } \
      /* card_height (issue #1221): the card with a moment and five lines was 184.4 px high on main (moment on two lines); now it is lower */ \
      if (/\\d{4} at /.test(r.innerText) && r.getBoundingClientRect().height >= 184) return 'a card with a moment is ' + Math.round(r.getBoundingClientRect().height) + ' px high, main had 184 px'; } \
    if (!email) return 'no card shows an email of 18 letters, so the one-line test did not run'; \
    if (!moment) return 'no card shows a moment, so the one-line and height tests did not run'; \
    return ''; })()";
