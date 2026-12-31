// The measurable look of the global search (issue #29, review rounds 1 and 2), one part at a time; each part returns its faults.
// The Rust step wraps this file in a function and calls `searchLook(part)`, so the names below stay inside that call.
// header-wide: the search box of the header sits in the middle of the bar (so a longer name beside it never moves it), 240 px wide,
//   over nothing else; its key hint is in the admin's font, centred in its cap and on the line of the word, and both read at 4.5:1.
// header-phone: a search button in the row of the header, as high as Sign out and on its line, 8 px or more from the next button,
//   named "Search"; the row still fits the window and the product name stays, 20 px or more from the search button.
// dialog: the first hit is chosen as soon as the hits show; every hit has the collection's icon and an arrow; the key caps of the foot
//   share one font, size and height; "All results" is a button with a ground or an edge; on a phone the dialog has a 44 px close button,
//   ends under its hits instead of filling the screen, and "All results" takes the whole foot.
// page: the box and the card of the results take the width of the page head, and a typed text has a clear button.

const q = s => document.querySelector(s);
const box = e => e.getBoundingClientRect();
const cs = e => getComputedStyle(e);
const mid = r => r.top + r.height / 2;
const seen = e => !!e && box(e).width > 0;

function lum(c) {
  const parts = (c.match(/[\d.]+/g) ?? ['0', '0', '0']).slice(0, 3);
  const [r, g, b] = parts.map(v => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(x, y) {
  const [a, b] = [lum(x), lum(y)].sort((m, n) => n - m);
  return (a + 0.05) / (b + 0.05);
}

const clear = c => c === 'transparent' || /^rgba\(.*,\s*0\)$/.test(c);

// The first ground under `e` that is not see-through.
function back(e) {
  for (let p = e; p; p = p.parentElement) { const c = cs(p).backgroundColor; if (!clear(c)) return c; }
  return 'rgb(255, 255, 255)';
}

function textMid(e) {
  const g = document.createRange();
  g.selectNodeContents(e);
  return mid(g.getBoundingClientRect());
}

// The key caps in `e`: in the font of `e`, 12 px or more, the text in the middle of the cap, readable; all of one height.
function keyCaps(e, out, where) {
  const keys = [...e.querySelectorAll('.kbd')];
  if (!keys.length) out.push(`${where} shows no key hint`);
  for (const k of keys) {
    if (/mono/i.test(cs(k).fontFamily) || cs(k).fontFamily !== cs(e).fontFamily) out.push(`a key cap of ${where} is set in ${cs(k).fontFamily}`);
    if (parseFloat(cs(k).fontSize) < 12) out.push(`a key cap of ${where} is ${cs(k).fontSize}`);
    if (Math.abs(textMid(k) - mid(box(k))) > 1) out.push(`the text of ${k.textContent} is ${(textMid(k) - mid(box(k))).toFixed(1)} px off the middle of its cap`);
    const r = ratio(cs(k).color, back(k));
    if (r < 4.5) out.push(`the key cap ${k.textContent} reads at ${r.toFixed(2)}:1`);
  }
  const heights = new Set(keys.map(k => Math.round(box(k).height)));
  if (heights.size > 1) out.push(`the key caps of ${where} are ${[...heights].join(', ')} px high`);
  return keys;
}

function headerWide(out) {
  const launcher = q('[data-testid=search-launcher]');
  const bar = box(q('[data-testid=app-header]')), l = box(launcher);
  const centre = (l.left + l.right) / 2 - (bar.left + bar.right) / 2;
  if (Math.abs(centre) > 1) out.push(`the search box is ${Math.round(centre)} px from the middle of the bar`);
  if (Math.round(l.width) !== 240) out.push(`the search box is ${Math.round(l.width)} px wide, not 240`);
  for (const e of document.querySelectorAll('[data-testid=app-header] > *, [data-testid=app-header] .header-user > *')) {
    if (e === launcher || e.contains(launcher) || !seen(e) || e.classList.contains('header-spacer')) continue; // the spacer is empty room
    const r = box(e);
    if (r.left < l.right && r.right > l.left) out.push(`the search box lies over ${e.dataset.testid || e.className}`);
  }
  const word = launcher.querySelector('.search-launcher-text');
  const said = ratio(cs(word).color, back(word));
  if (said < 4.5) out.push(`the word of the search box reads at ${said.toFixed(2)}:1`);
  for (const k of keyCaps(launcher, out, 'the search box')) {
    if (Math.abs(mid(box(k)) - textMid(word)) > 1) out.push(`the key hint is ${(mid(box(k)) - textMid(word)).toFixed(1)} px off the line of the word`);
  }
}

function headerPhone(out) {
  const launcher = q('[data-testid=search-launcher]'), signOut = box(q('[data-testid=sign-out]'));
  if (!seen(launcher)) { out.push('the header of a phone has no search button'); return; }
  const l = box(launcher);
  if (Math.abs(l.height - signOut.height) > 1) out.push(`the search button is ${l.height} px high, Sign out ${signOut.height}`);
  if (Math.abs(mid(l) - mid(signOut)) > 1) out.push('the search button is not on the line of Sign out');
  if (l.width < 44 || l.height < 44) out.push(`the search button is ${l.width} by ${l.height} px`);
  const row = [...document.querySelectorAll('[data-testid=app-header] .header-user > *')].filter(seen).map(box);
  const next = row.filter(r => r.left >= l.right).sort((a, b) => a.left - b.left)[0];
  if (next && next.left - l.right < 7.5) out.push(`the search button is ${Math.round(next.left - l.right)} px from the next button`);
  if (!launcher.textContent.trim().startsWith('Search')) out.push(`the search button is named ${launcher.textContent.trim()}`);
  if (document.documentElement.scrollWidth > innerWidth + 1) out.push(`the page is ${document.documentElement.scrollWidth} px wide`);
  const name = q('[data-testid=app-header] .brand-name');
  if (!seen(name)) out.push('the header lost the product name');
  else if (l.left - box(name).right < 20) out.push(`the product name is ${Math.round(l.left - box(name).right)} px from the search button`);
}

// The foot: one kind of key cap, and "All results" a button (a ground or an edge), the whole row on a phone.
function foot(out) {
  const f = q('.search-dialog-foot'), all = q('[data-testid=search-all]');
  if (innerWidth > 600) keyCaps(f, out, 'the foot');
  if (!seen(all)) { out.push('the foot has no All results button'); return; }
  if (clear(cs(all).backgroundColor) && parseFloat(cs(all).borderTopWidth) === 0) out.push('All results has no ground and no edge');
  if (innerWidth <= 600) {
    const inner = box(f).width - parseFloat(cs(f).paddingLeft) - parseFloat(cs(f).paddingRight);
    if (Math.abs(box(all).width - inner) > 1) out.push(`All results is ${Math.round(box(all).width)} px wide in a foot of ${Math.round(inner)}`);
    if (box(all).height < 44) out.push(`All results is ${box(all).height} px high`);
  }
}

// The close button of a phone: 44 px, its icon in the middle; the dialog ends under its hits.
function phoneClose(out) {
  const close = q('[data-testid=search-close]');
  if (!seen(close) || box(close).height < 44 || box(close).width < 44) out.push('the dialog on a phone has no 44 px close button');
  const x = close?.querySelector('svg'), c = close && box(close), i = x && box(x);
  if (!i || Math.abs((i.left + i.right) / 2 - (c.left + c.right) / 2) > 1 || Math.abs(mid(i) - mid(c)) > 1) out.push('the close icon is not in the middle of its button');
  const d = box(q('[data-testid=search-dialog]'));
  if (d.height > innerHeight - 40) out.push(`the dialog is ${Math.round(d.height)} px high for a few hits in a window of ${innerHeight}`);
}

function dialog(out) {
  const input = q('[data-testid=search-input]'), first = q('#search-hit-0');
  if (!first?.classList.contains('active') || input.getAttribute('aria-activedescendant') !== 'search-hit-0') out.push('the first hit is not chosen when the hits show');
  for (const h of document.querySelectorAll('[data-testid=search-hit]')) {
    if (!h.querySelector('.coll-icon svg')) out.push(`the hit ${h.textContent} has no collection icon`);
    if (!h.querySelector('.search-hit-go svg')) out.push(`the hit ${h.textContent} has no arrow`);
  }
  foot(out);
  if (innerWidth <= 600) phoneClose(out);
}

function page(out) {
  const head = box(q('main .page-head')), b = box(q('.search-page-box')), card = q('.search-page-card');
  if (Math.abs(b.width - head.width) > 1) out.push(`the search box is ${Math.round(b.width)} px wide under a page head of ${Math.round(head.width)}`);
  if (card && Math.abs(box(card).width - head.width) > 1) out.push(`the results are ${Math.round(box(card).width)} px wide under a page head of ${Math.round(head.width)}`);
  const x = q('[data-testid=search-page-clear]');
  if (!seen(x)) out.push('the search box of the page has no clear button');
  else if (innerWidth <= 600 && (box(x).height < 44 || box(x).width < 44)) out.push(`the clear button is ${box(x).width} by ${box(x).height} px`);
  for (const h of document.querySelectorAll('[data-testid=search-hit]')) if (!h.querySelector('.coll-icon svg')) out.push(`the hit ${h.textContent} has no collection icon`);
}

function searchLook(part) {
  const out = [];
  ({ 'header-wide': headerWide, 'header-phone': headerPhone, dialog, page })[part](out);
  return out;
}
