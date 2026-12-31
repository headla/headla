//! What is measured on every screen of a narrow window: the page does not scroll sideways (only a table's own
//! area may), nothing is drawn outside the window, no text is cut off, and, on a phone, every button, link and field
//! is a target of at least 44 CSS pixels, a field has text of at least 16 pixels (below that iOS Safari zooms the page
//! when it gets the focus) and a dialog fits the window with its footer in view. The measuring is one JavaScript function
//! that answers with a list of problems, each naming the element; the list is empty when the screen is right.

use crate::driver::Admin;

/// The smallest touch target on a phone, in CSS pixels (the issue asks for 44; WCAG 2.5.8 asks for 24).
pub const TOUCH: u32 = 44;

/// The smallest text of a field on a phone, in CSS pixels: with less, iOS Safari zooms the page when the field gets the focus.
pub const FIELD_TEXT: u32 = 16;

/// The measuring function; `__TOUCH__` is the smallest target in pixels, or 0 when targets are not measured.
const AUDIT: &str = r#"(() => {
  const W = innerWidth, MIN = __TOUCH__, TEXT = __TEXT__, out = [];
  const shown = (el) => {
    const s = getComputedStyle(el);
    if (s.visibility !== 'visible' || s.display === 'none') return false;
    const r = el.getBoundingClientRect();
    // Text for screen readers only is 1px on purpose; it is not drawn.
    return r.width > 1 && r.height > 1;
  };
  const label = (el) => {
    const id = el.getAttribute('data-testid') || el.getAttribute('aria-label') || el.id || '';
    const cls = typeof el.className === 'string' ? el.className.trim().split(/\s+/).slice(0, 2).join('.') : '';
    const text = (el.innerText || el.value || '').trim().replace(/\s+/g, ' ').slice(0, 24);
    return el.tagName.toLowerCase() + (id ? '[' + id + ']' : '') + (cls ? '.' + cls : '') + (text ? ' "' + text + '"' : '');
  };
  // The nearest ancestor that clips or scrolls its content sideways.
  const clipper = (el) => {
    for (let p = el.parentElement; p && p !== document.body && p !== document.documentElement; p = p.parentElement) {
      const o = getComputedStyle(p).overflowX;
      if (o !== 'visible') return p;
    }
    return null;
  };
  // Is something between `c` and `top` a box that scrolls or clips sideways (so `c` reaching far right is its own business)?
  const scrolls = (c, top) => { for (let p = c.parentElement; p && p !== top; p = p.parentElement) if (getComputedStyle(p).overflowX !== 'visible') return true; return false; };
  const de = document.documentElement;
  if (de.scrollWidth > W + 1) out.push('the page is ' + (de.scrollWidth - W) + 'px wider than the window');
  const main = document.querySelector('main');
  if (main && main.scrollWidth > main.clientWidth + 1) {
    // Name the widest things that reach past the right edge of main, so the fix goes to the right element.
    const edge = main.getBoundingClientRect().right;
    const wide = [...main.querySelectorAll('*')].filter((e) => !e.closest('svg') && getComputedStyle(e).position !== 'fixed' && e.getBoundingClientRect().right > edge + 1).slice(0, 4).map((e) => label(e) + ' right ' + Math.round(e.getBoundingClientRect().right) + ' of ' + Math.round(edge)).join(', ');
    out.push('main scrolls sideways by ' + (main.scrollWidth - main.clientWidth) + 'px' + (wide ? ' (reached by ' + wide + ')' : ''));
  }
  for (const el of document.querySelectorAll('body *')) {
    if (el.closest('svg') && el.tagName.toLowerCase() !== 'svg') continue;
    if (!shown(el)) continue;
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    if ((r.right > W + 1 || r.left < -1) && !clipper(el) && s.position !== 'fixed') {
      out.push(label(el) + ' is drawn outside the window (' + Math.round(r.left) + '..' + Math.round(r.right) + ' of ' + W + ')');
      continue;
    }
    const clips = s.overflowX === 'hidden' || s.overflowX === 'clip';
    if (clips && el.scrollWidth > el.clientWidth + 1 && (el.innerText || '').trim()) {
      const inTable = !!el.closest('table, [role=grid], [role=table]');
      if (s.textOverflow !== 'ellipsis') {
        const right = el.getBoundingClientRect().right;
        const past = [...el.querySelectorAll('*')].filter((c) => !c.closest('svg') && shown(c) && !scrolls(c, el) && c.getBoundingClientRect().right > right + 1).slice(0, 2).map((c) => label(c) + ' right ' + Math.round(c.getBoundingClientRect().right) + ' of ' + Math.round(right)).join(', ');
        out.push(label(el) + ' cuts its text off (content ' + el.scrollWidth + 'px in ' + el.clientWidth + 'px' + (past ? '; past the edge: ' + past : '') + ')');
      }
      else if (!inTable && !el.title && !el.getAttribute('aria-label')) out.push(label(el) + ' ends its text with "…" and has no title');
    }
  }
  if (MIN > 0) {
    const sel = 'button, a[href], [role=button], [role=tab], [role=menuitem], [role=option], [role=switch], [role=link], [role=slider], summary, select, textarea, input:not([type=hidden])';
    for (const el of document.querySelectorAll(sel)) {
      if (!shown(el) || el.closest('[aria-hidden=true]')) continue;
      let r = el.getBoundingClientRect();
      // A link that is only drawn when it has the focus (the skip link) waits above the window.
      if (r.right <= 0 || r.left >= W || r.bottom <= 0) continue;
      if (el.matches('input[type=checkbox], input[type=radio]')) {
        const l = el.closest('label') || (el.id && document.querySelector('label[for="' + el.id + '"]'));
        if (l) r = l.getBoundingClientRect();
      }
      let p = el.parentElement;
      while (p && getComputedStyle(p).display === 'contents') p = p.parentElement;
      const inline = el.tagName === 'A' && getComputedStyle(el).display === 'inline' && p && (p.innerText || '').trim().length > (el.innerText || '').trim().length + 3;
      if (inline) continue;
      const text = (el.innerText || el.value || '').trim();
      // The target is the box and the hit area a control draws through its `::after` (issue #1168: the box is the drawn button).
      const hit = getComputedStyle(el, '::after'), reach = hit.content !== 'none' && hit.position === 'absolute' ? [parseFloat(hit.width) || 0, parseFloat(hit.height) || 0] : [0, 0];
      const [w, h] = [Math.max(r.width, reach[0]), Math.max(r.height, reach[1])];
      // A hit area that a clipping ancestor cuts off is no target: the point 2 px inside each end of it must land on the control.
      if (reach[0] > r.width + 1 && r.left >= 0 && r.right <= W) for (const side of [-1, 1]) {
        const x = r.left + r.width / 2 + side * (reach[0] / 2 - 2), y = r.top + r.height / 2;
        // Only a control that is whole in the window is probed (one in a table's own scroll area is not), and only a point in the window can be asked; a control that lies beside this one may cover the end of the area (they share the 44 px of a row), and an open menu or dialog lies over the page.
        const top = x > 0 && x < W && y > 0 && y < innerHeight ? document.elementFromPoint(x, y) : el;
        if (!(top && (el.contains(top) || top.closest('button, a[href], [role=button], .popover-scrim, .modal')))) out.push(label(el) + ' has its hit area cut off on its ' + (side < 0 ? 'left' : 'right') + ' side, at ' + Math.round(x) + ' px it reaches ' + (top ? label(top) : 'nothing'));
      }
      if (h < MIN - 0.5) out.push(label(el) + ' is ' + Math.round(h) + 'px tall');
      else if (!text && w < MIN - 0.5) out.push(label(el) + ' is ' + Math.round(w) + 'px wide');
    }
  }
  if (MIN > 0) {
    // On a phone the name of a row and the second line of a cell show whole, on as many lines as they need, and an empty field shows its
    // whole placeholder (issue #341: titles and "who · what" cut with "…", "Search author" cut at the box's edge).
    for (const el of document.querySelectorAll('.dt-link-cell > span:not(.badge), .phone-line')) {
      const cell = el.closest('.dt-cell'), c = cell && cell.getBoundingClientRect(), r = el.getBoundingClientRect();
      const spills = !!c && (r.top < c.top - 1 || r.bottom > c.bottom + 1);
      if (shown(el) && (spills || el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)) out.push(label(el) + ' is cut off in its row');
    }
    const pen = document.createElement('canvas').getContext('2d');
    for (const el of document.querySelectorAll('input[placeholder]:placeholder-shown')) {
      if (!shown(el) || !el.placeholder) continue;
      const s = getComputedStyle(el);
      pen.font = s.fontWeight + ' ' + s.fontSize + ' ' + s.fontFamily;
      const room = el.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight);
      const need = pen.measureText(el.placeholder).width;
      if (need > room + 1) out.push(label(el) + ' cuts its placeholder "' + el.placeholder + '" (needs ' + Math.round(need) + 'px, has ' + Math.round(room) + 'px of a ' + Math.round(el.getBoundingClientRect().width) + 'px box)');
    }
  }
  if (TEXT > 0) {
    // iOS Safari zooms the page when a field with text under 16px gets the focus.
    const fields = 'input:not([type=hidden]):not([type=checkbox]):not([type=radio]):not([type=range]), select, textarea';
    for (const el of document.querySelectorAll(fields)) {
      if (!shown(el) || el.closest('[aria-hidden=true]')) continue;
      const size = parseFloat(getComputedStyle(el).fontSize);
      if (size < TEXT - 0.01) out.push(label(el) + ' has ' + size + 'px text (iOS zooms the page below ' + TEXT + 'px)');
    }
  }
  if (MIN > 0) {
    // A dialog fills the window at most, and its footer (the buttons) is in view without scrolling the page.
    const modal = document.querySelector('.modal');
    if (modal && shown(modal)) {
      const r = modal.getBoundingClientRect();
      if (r.height > innerHeight + 1) out.push(label(modal) + ' is ' + Math.round(r.height) + 'px tall in a window of ' + innerHeight + 'px');
      const foot = modal.querySelector('.modal-foot');
      if (foot && foot.getBoundingClientRect().bottom > innerHeight + 1) out.push('the footer of ' + label(modal) + ' is below the window');
    }
  }
  return [...new Set(out)].slice(0, 12);
})()"#;

/// The JavaScript that measures the page; `touch` also measures the size of the targets.
pub fn script(touch: bool) -> String {
    AUDIT
        .replace("__TOUCH__", &if touch { TOUCH } else { 0 }.to_string())
        .replace("__TEXT__", &if touch { FIELD_TEXT } else { 0 }.to_string())
}

/// Measure the page the browser shows now: the problems found, each starting with `place`.
pub async fn page(a: &Admin, place: &str, touch: bool) -> Vec<String> {
    match a.eval::<Vec<String>>(&script(touch)).await {
        Ok(list) => list.into_iter().map(|p| format!("{place}: {p}")).collect(),
        Err(e) => vec![format!("{place}: could not measure: {e}")],
    }
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
