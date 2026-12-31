//! The layout measuring (issue #309): one JavaScript function that takes a root element and answers with a list of faults that a person looking at
//! the page would see. Each fault is a line that starts with its rule and names the element and the numbers that were measured.
//!
//! * `rows`: the controls of one table row, toolbar or form row (the direct children of a row, or the first control of each cell of a table
//!   row) are as high as each other, buttons among buttons and fields among fields (1 px of difference is allowed), and those that are on one
//!   line are centred on it;
//! * `columns`: the columns that say they are of one kind (`data-col-kind="action"`) of a table have one width;
//! * `align`: an element that says what it lines up with (`data-align-with="<selector>"`) starts where that element starts, and the words of a
//!   right-aligned header end where the numbers of its column end (issue #995), and a block that says `data-align-row-end` and has wrapped onto a row
//!   of its own ends where the row above it ends, on the left in a right-to-left page (issues #1167 and #1208);
//! * `cut-off`: no text is cut off by its box unless the element, or one around it, has a `title` with the whole text (the cells of a table
//!   have their own tooltip), and no button, badge or cell has its text under another block that is on screen (a sticky column covers it);
//! * `wrap`: no button, tab, badge or cell has its text on a second line, and no hint or label is squeezed into a column under 120 px that
//!   wraps it onto three lines or more (a hint of one word per line, issue #365);
//! * `overlap`: the parts of one form field (label, hint, toggle bar, box) do not lie over each other (2 px of overlap is allowed);
//! * `fit`: (the articles and the activity beside the open panel, named in `PENDING`, are not measured yet) a table's scroll box does not scroll sideways on a window wider than a phone (its last columns would be cut off or missing; a phone's
//!   tables scroll by design), and no column of it has its text cut
//!   while another has room to spare, and no heading is cut (issue #1061);
//! * `text`: no visible text, label, title or placeholder shows a raw key of the language files, `…`, `...`, `undefined`, `null`, `NaN`, `[object`, a date written as `2026-09-18T14:30` or a list written as JSON (`["guide"]`).
//!
//! `data-same-width="<kind>"` on buttons says that all buttons of that kind on the page are as wide as each other (rule `columns`), and
//! `data-align-ink-end="<selector>"` on a control (or a block of buttons) says that the edge it is drawn with, a transparent touch border
//! left out, is where the content of that element ends (rule `align`); `data-align-ink="<selector>"` says the same for the start edge (issue #1168).
//!
//! A rule is turned off for an element and what is in it with `data-layout-ok="<rule>: <reason>"` (several rules are separated by `;`); the
//! reason is part of the code, so a person who reads it knows why it is fine.

/// The rules, as the faults start.
pub const RULES: [&str; 8] = ["rows", "columns", "align", "cut-off", "wrap", "overlap", "text", "fit"];

/// The function: `(root) => [faults]`.
pub const AUDIT: &str = concat!(r#"((root) => {
  const out = [];
  const live = (el) => {
    const s = getComputedStyle(el);
    if (s.visibility !== 'visible' || s.display === 'none') return false;
    const r = el.getBoundingClientRect();
    return r.width > 1 && r.height > 1 && !el.closest('[aria-hidden=true]') && !el.closest('svg');
  };
  const label = (el) => {
    const id = el.getAttribute('data-testid') || el.getAttribute('aria-label') || el.id || '';
    const cls = typeof el.className === 'string' ? el.className.trim().split(/\s+/).slice(0, 2).join('.') : '';
    const text = (el.innerText || el.value || '').trim().replace(/\s+/g, ' ').slice(0, 24);
    return el.tagName.toLowerCase() + (id ? '[' + id + ']' : '') + (cls ? '.' + cls : '') + (text ? ' "' + text + '"' : '');
  };
  const ok = (el, rule) => {
    for (let p = el; p && p !== document.documentElement; p = p.parentElement) {
      const v = p.getAttribute && p.getAttribute('data-layout-ok');
      if (v && v.split(';').some((x) => { const i = x.indexOf(':'); return i > 0 && x.slice(0, i).trim() === rule && x.slice(i + 1).trim().length > 2; })) return true;
    }
    return false;
  };
  const all = [...root.querySelectorAll('*')].filter(live);

  // rows: controls of one row are as high as each other and centred on one line.
  const CONTROL = '.select-box, .field-box, input:not([type=hidden]):not([type=checkbox]):not([type=radio]):not([type=range]), select, textarea, button, .btn';
  // A checkbox, a switch, a tab and the cell of a table are not buttons of a row, and a part of a control (the clear button of a select) is not a control of it.
  const PART = '[role=columnheader], [role=gridcell], [role=cell], [role=tab], [aria-checked], .cb, .sw, .dt-cell';
  const control = (el) => el.matches(CONTROL) && !el.matches(PART);
  const kind = (el) => (el.matches('button, .btn') ? 'buttons' : 'fields');
  const items = (c) => [...c.children]
    .map((ch) => (control(ch) ? ch : c.matches('tr, [role=row]') ? [...ch.querySelectorAll(CONTROL)].find(control) : null))
    .filter((x) => x && live(x));
  const rowy = (c) => { const d = getComputedStyle(c); return (d.display.includes('flex') && !d.flexDirection.startsWith('column')) || d.display.includes('grid') || c.matches('tr, [role=row]'); };
  for (const c of all.filter((x) => rowy(x) && !x.matches(CONTROL))) {
    const list = items(c);
    if (list.length < 2 || ok(c, 'rows')) continue;
    for (const k of ['buttons', 'fields']) {
      const hs = list.filter((x) => kind(x) === k).map((x) => Math.round(x.getBoundingClientRect().height * 10) / 10);
      if (hs.length > 1 && Math.max(...hs) - Math.min(...hs) > 1) out.push('rows: ' + label(c) + ' has ' + k + ' of different heights (' + hs.join(' / ') + ' px)');
    }
    const boxes = list.map((x) => x.getBoundingClientRect());
    for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i], b = boxes[j];
      const shared = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      const mid = Math.abs((a.top + a.bottom) / 2 - (b.top + b.bottom) / 2);
      if (shared > 2 && mid > 1) out.push('rows: ' + label(c) + ' has controls on one line that are not centred (' + Math.round(mid * 10) / 10 + ' px apart)');
    }
  }

  // columns: the columns of one kind of a table have one width.
  const kinds = new Map();
  for (const el of root.querySelectorAll('[data-col-kind]')) {
    if (!live(el) || ok(el, 'columns')) continue;
    const t = el.closest('table, [role=grid], [role=table]') || document.body;
    const key = el.getAttribute('data-col-kind');
    if (!kinds.has(t)) kinds.set(t, new Map());
    const m = kinds.get(t);
    m.set(key, [...(m.get(key) || []), Math.round(el.getBoundingClientRect().width * 10) / 10]);
  }
  for (const [t, m] of kinds) for (const [k, ws] of m) {
    if (Math.max(...ws) - Math.min(...ws) > 1) out.push('columns: ' + label(t) + ' has columns of kind "' + k + '" of different widths (' + ws.join(' / ') + ' px)');
  }

  // align: the start of the content of a block is the start of the element it says it lines up with.
  const start = (el) => { const s = getComputedStyle(el); return el.getBoundingClientRect().left + parseFloat(s.paddingLeft) + parseFloat(s.borderLeftWidth); };
  for (const el of root.querySelectorAll('[data-align-with]')) {
    if (!live(el) || ok(el, 'align')) continue;
    const sel = el.getAttribute('data-align-with');
    const target = [...document.querySelectorAll(sel)].find(live);
    if (!target) { out.push('align: ' + label(el) + ' says it lines up with ' + sel + ', which is not on the page'); continue; }
    const a = start(el), b = start(target);
    if (Math.abs(a - b) > 2) out.push('align: ' + label(el) + ' starts at ' + Math.round(a) + ' px, not at ' + Math.round(b) + ' px where ' + label(target) + ' starts');
  }

  // align, wrapped (issue #1167): a block of a wrapped row of filters ends where the row above it ends (2 px allowed), on the left in a
  // right-to-left page (issue #1208). How many blocks had a row above them is counted, so a step can tell that something was measured.
  let rowEnds = 0;
  for (const el of root.querySelectorAll('[data-align-row-end]')) {
    if (!live(el) || ok(el, 'align')) continue;
    const rtl = getComputedStyle(el.parentElement).direction === 'rtl';
    const endOf = (boxes) => (rtl ? Math.min(...boxes.map((b) => b.left)) : Math.max(...boxes.map((b) => b.right)));
    const r = el.getBoundingClientRect();
    // The ink: the box and what is drawn in it, so a box inside that is wider than its block counts.
    const inkEnd = endOf([r, ...[...el.querySelectorAll('*')].filter(live).map((x) => x.getBoundingClientRect())]);
    const above = [...el.parentElement.children].filter((x) => x !== el && live(x)).map((x) => x.getBoundingClientRect()).filter((b) => b.bottom <= r.top + 2);
    if (!above.length) continue;
    rowEnds++;
    const end = endOf(above.filter((b) => b.top >= Math.max(...above.map((x) => x.top)) - 2));
    if (Math.abs(inkEnd - end) > 2) out.push('align: ' + label(el) + ' ends at ' + Math.round(inkEnd) + ' px, not at ' + Math.round(end) + ' px where the row above it ends');
  }
  window.__rowEndsMeasured = rowEnds;

  // align, ink: where a control is drawn starts (or ends) where the content of the element it names starts (or ends). A touch box (a transparent
  // border, or a button drawn by its `::before`) is not the drawn button, so the edge is the drawn one. A selector that starts with `^` is read inside
  // the closest ancestor it names: `^.dt .dt-toolbar` is the toolbar of the table the control is in.
  const inkEdge = (b, end) => { const s = getComputedStyle(b), p = getComputedStyle(b, '::before'), k = end ? 'Right' : 'Left'; let d = /transparent|, 0\)/.test(s['border' + k + 'Color']) ? parseFloat(s['border' + k + 'Width']) : 0; if (p.content !== 'none' && p.position === 'absolute' && parseFloat(p['border' + k + 'Width']) > 0) d += parseFloat(p[end ? 'right' : 'left']) || 0; const r = b.getBoundingClientRect(); return end ? r.right - d : r.left + d; };
  const parts = (el) => (el.matches('button, .btn') ? [el] : [...el.querySelectorAll('button, .btn')].filter(live));
  const named = (el, sel) => { if (!sel.startsWith('^')) return [...document.querySelectorAll(sel)].find(live); const i = sel.indexOf(' '); const up = el.closest(sel.slice(1, i)); return up && [...up.querySelectorAll(sel.slice(i + 1))].find(live); };
  const content = (el) => { const s = getComputedStyle(el), r = el.getBoundingClientRect(); return [r.left + parseFloat(s.paddingLeft) + parseFloat(s.borderLeftWidth), r.right - parseFloat(s.paddingRight) - parseFloat(s.borderRightWidth)]; };
  for (const [attr, end] of [['data-align-ink', false], ['data-align-ink-end', true]]) for (const el of root.querySelectorAll('[' + attr + ']')) {
    if (!live(el) || ok(el, 'align')) continue;
    const sel = el.getAttribute(attr), target = named(el, sel), ps = parts(el);
    if (!target || !ps.length) { out.push('align: ' + label(el) + ' says it ' + (end ? 'ends' : 'starts') + ' with ' + sel + ', which is not on the page'); continue; }
    const right = end !== (getComputedStyle(el).direction === 'rtl'), // the start is on the right in a right-to-left language
      a = right ? Math.max(...ps.map((x) => inkEdge(x, true))) : Math.min(...ps.map((x) => inkEdge(x, false))), b = content(target)[right ? 1 : 0];
    if (Math.abs(a - b) > 1.5) out.push('align: ' + label(el) + ' is drawn ' + (end ? 'to ' : 'from ') + Math.round(a * 10) / 10 + ' px, not ' + (end ? 'to ' : 'from ') + Math.round(b * 10) / 10 + ' px where the content of ' + label(target) + (end ? ' ends' : ' starts'));
  }

  // columns, same width: buttons of one kind are as wide as each other.
  const same = new Map();
  for (const el of root.querySelectorAll('[data-same-width]')) {
    if (!live(el) || ok(el, 'columns')) continue;
    const k = el.getAttribute('data-same-width');
    same.set(k, [...(same.get(k) || []), Math.round(el.getBoundingClientRect().width * 10) / 10]);
  }
  for (const [k, ws] of same) if (Math.max(...ws) - Math.min(...ws) > 1) out.push('columns: buttons of kind "' + k + '" have different widths (' + ws.join(' / ') + ' px)');

"#, include_str!("audit_tables.js"), r#"
  // cut-off: text that does not fit its box has its whole text in a title (a table has its own tooltip).
  for (const el of all) {
    const s = getComputedStyle(el);
    if (!(s.overflowX === 'hidden' || s.overflowX === 'clip') || el.scrollWidth <= el.clientWidth + 1) continue;
    if (!(el.innerText || '').trim() || ok(el, 'cut-off') || el.closest('[title], table, [role=grid], [role=table]')) continue;
    out.push('cut-off: ' + label(el) + ' cuts its text off (' + el.scrollWidth + ' px of text in ' + el.clientWidth + ' px) and has no title with the whole text');
  }

  // cut-off, covered: the text of a button, badge or cell lies under a sticky block (a pinned column of a sideways table covers what scrolls
  // under it). Such text is cut off, however the page's own boxes measure. Only the part of the text its scroll boxes show is looked at
  // (a row scrolled out of its card is not covered), and only a sticky block counts (an open dialog over the page is meant).
  const stickyOf = (h) => {
    for (let p = h; p && p !== document.body; p = p.parentElement) if (getComputedStyle(p).position === 'sticky') return p;
    return null;
  };
  const shownPart = (el, r) => {
    let [l, t, rt, b] = [r.left, r.top, r.right, r.bottom];
    for (let p = el; p && p !== document.body; p = p.parentElement) {
      if (getComputedStyle(p).overflow === 'visible') continue;
      const c = p.getBoundingClientRect();
      [l, t, rt, b] = [Math.max(l, c.left), Math.max(t, c.top), Math.min(rt, c.right), Math.min(b, c.bottom)];
    }
    return rt - l >= 2 && b - t >= 2 ? { l, t, rt, b } : null;
  };
  // The box that scrolls an element: a pinned block covers only what scrolls in its own box (a drawer over the page is not a pinned column).
  const scrollerOf = (e) => {
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) if (/(auto|scroll)/.test(getComputedStyle(p).overflowX)) return p;
    return document.body;
  };
  // Text that is partly in the open and partly under a pinned block is cut; text wholly under it is hidden, as text scrolled out is.
  const coveredBy = (el) => {
    const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      if (!n.nodeValue.trim()) continue;
      const rg = document.createRange();
      rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) {
        const s = shownPart(el, r);
        if (!s) continue;
        const y = (s.t + s.b) / 2;
        let [cover, open] = [null, false];
        for (const x of [s.l + 1, (s.l + s.rt) / 2, s.rt - 1]) {
          const hit = document.elementFromPoint(x, y);
          if (hit && (el.contains(hit) || hit.contains(el))) open = true;
          const pin = hit && !el.contains(hit) && !hit.contains(el) ? stickyOf(hit) : null;
          if (pin && live(pin) && !pin.contains(el) && scrollerOf(pin).contains(el)) cover = pin;
        }
        if (cover && open) return cover;
      }
    }
    return null;
  };
  // Only what is in the window can be hit: an element above or below it is brought in (the page alone scrolls, upright, so no sideways
  // scroll box moves), and the page goes back where it was.
  const [sx, sy] = [window.scrollX, window.scrollY];
  for (const el of all.filter((x) => x.matches('button, .btn, [role=button], [role=tab], th, td, [role=gridcell], [role=columnheader], .badge, .chip') && !x.matches('[aria-checked], .cb') && (x.innerText || '').trim())) {
    if (ok(el, 'cut-off')) continue;
    const r = el.getBoundingClientRect();
    if (r.top < 0 || r.bottom > window.innerHeight) window.scrollBy({ top: r.top - window.innerHeight / 3, behavior: 'instant' });
    const hit = coveredBy(el);
    // Beside the open panel the articles and activity lists scroll sideways and their pinned preview button lies over a cell (#1123): only that
    // button, in only these lists, is left out; any other column over a cell is a fault there too.
    if (hit && PENDING && el.closest(PENDING) && hit.closest('.dt-preview')) continue;
    if (hit) out.push('cut-off: ' + label(el) + ' is covered by ' + label(hit) + ', so its text is cut off');
  }
  window.scrollTo({ left: sx, top: sy, behavior: 'instant' });

  // wrap: a button, tab, badge or cell keeps its text on one line.
  const lines = (el) => {
    const tops = [];
    const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      if (!n.nodeValue.trim()) continue;
      const rg = document.createRange();
      rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) if (r.width > 0 && r.height > 0) tops.push(r.top);
    }
    tops.sort((a, b) => a - b);
    const step = parseFloat(getComputedStyle(el).fontSize) * 0.8;
    return tops.reduce((n, t, i) => (i === 0 || t - tops[i - 1] > step ? n + 1 : n), 0);
  };
  for (const el of all.filter((x) => x.matches('button, .btn, [role=button], [role=tab], th, td, .badge, .chip') && !x.matches('[aria-checked], .cb'))) {
    if (ok(el, 'wrap')) continue;
    const n = lines(el);
    if (n > 1) out.push('wrap: ' + label(el) + ' has its text on ' + n + ' lines');
  }

  // wrap, narrow: a hint or a label in a column under 120 px breaks into three lines or more (one word to a line).
  for (const el of all.filter((x) => x.matches('.description, .label'))) {
    if (ok(el, 'wrap') || el.getBoundingClientRect().width >= 120) continue;
    const n = lines(el);
    if (n > 2) out.push('wrap: hint ' + label(el) + ' is ' + Math.round(el.getBoundingClientRect().width) + ' px wide and has its text on ' + n + ' lines');
  }

  // overlap: the parts of one form field stand one under the other, none over another.
  for (const f of all.filter((x) => x.matches('.field') && !ok(x, 'overlap'))) {
    // The label and the toggle of a Markdown field stand together in `.md-head`: its parts are compared too.
    const parts = [...f.children].flatMap((c) => (c.matches('.md-head') ? [...c.children] : [c])).filter((x) => live(x) && !ok(x, 'overlap'));
    for (let i = 0; i < parts.length; i++) for (let j = i + 1; j < parts.length; j++) {
      const a = parts[i].getBoundingClientRect(), b = parts[j].getBoundingClientRect();
      const [w, h] = [Math.min(a.right, b.right) - Math.max(a.left, b.left), Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)];
      if (w > 2 && h > 2) out.push('overlap: ' + label(parts[i]) + ' lies over ' + label(parts[j]) + ' (' + Math.round(w) + ' x ' + Math.round(h) + ' px)');
    }
  }

  // text: no raw key, placeholder or unset value shows.
  const KEY = /\b(?:access|activity|auth|automations|common|components|files|items|jobs|mail|model|presentation|settings|shell|shared|system|users|ui)(?:-[a-z0-9]+){2,}\b/;
  // A date as the server writes it ("2026-09-18T14:30") and a list as JSON (["guide","schema"]) are not words for a person (issue #995).
  // The full ISO time is a tooltip on purpose (`title`, `aria-label`): the date pattern is for the words and placeholders a person reads.
  const RAW = /\bundefined\b|\bnull\b|\bNaN\b|\[object|^\[\s*"[^"]*"\s*(,\s*"[^"]*"\s*)*\]$/;
  const SHOWN = /\b\d{4}-\d\d-\d\dT\d\d:\d\d/;
  const tw = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = tw.nextNode(); n; n = tw.nextNode()) {
    const p = n.parentElement, t = n.nodeValue.trim();
    if (!t || !p || !live(p) || p.closest('script, style, noscript, textarea, pre, code') || ok(p, 'text')) continue;
    const content = !!p.closest('td, [role=gridcell]');
    // A word that ends in an ellipsis ("Search…") asks for something; one after a space or before a letter ("is …") is a value that is missing.
    // A shortened word before a closing mark ("(01a246f2…)", the Arabic activity line) ends where the ellipsis is (issue #380).
    if (/(^|\s)(…|\.\.\.)|(…|\.\.\.)[\p{L}\p{N}]/u.test(t)) out.push('text: ' + label(p) + ' shows "…" (' + t.slice(0, 40) + ')');
    else if (RAW.test(t) || SHOWN.test(t)) out.push('text: ' + label(p) + ' shows an unset value (' + t.slice(0, 40) + ')');
    else if (!content && KEY.test(t)) out.push('text: ' + label(p) + ' shows a key instead of words (' + t.slice(0, 40) + ')');
  }
  for (const el of root.querySelectorAll('[aria-label], [title], [placeholder]')) {
    if (!live(el) || ok(el, 'text')) continue;
    for (const a of ['aria-label', 'title', 'placeholder']) {
      const v = el.getAttribute(a) || '';
      if (KEY.test(v) || RAW.test(v) || (a === 'placeholder' && SHOWN.test(v))) out.push('text: ' + label(el) + ' has ' + a + ' "' + v.slice(0, 40) + '", a key or an unset value');
    }
  }
  return [...new Set(out)].slice(0, 40);
})"#);

/// The faults of the page the browser shows now, as a script.
pub fn script() -> String {
    format!("{AUDIT}(document.body)")
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
