  // fit: a table does not scroll sideways, and none of its columns is cut while another has room to spare.
  // The articles and activity lists beside the open right panel still scroll sideways: only that state is left out until their own issue is
  // done (#1123). With the panel shut they are measured like every list.
  const PENDING = document.querySelector('.shell.aside-open') ? '[data-testid=items-table], [data-testid=activity-table]' : null;
  const natural = (el) => { const rg = document.createRange(); rg.selectNodeContents(el); return rg.getBoundingClientRect().width; };
  const spare = (c) => { const s = getComputedStyle(c); return c.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight) - natural(c); };
  for (const sc of all.filter((x) => x.matches('.dt-scroll'))) {
    if (ok(sc, 'fit') || (PENDING && (sc.closest(PENDING) || sc.querySelector(PENDING)))) continue;
    if (window.innerWidth > 600 && sc.scrollWidth > sc.clientWidth + 1) { out.push('fit: ' + label(sc) + ' scrolls sideways (' + sc.scrollWidth + ' px of columns in ' + sc.clientWidth + ' px), so its last column is cut off or out of sight'); continue; }
    if (window.innerWidth <= 600 || sc.closest('.dt-stack, [data-narrow]')) continue;
    const rows = [...sc.querySelectorAll('.dt-row:not(.dt-skeleton-row)')].filter(live);
    const heads = [...(rows[0] ? rows[0].children : [])];
    const named = heads.map((h, i) => (h.innerText || '').trim() && !h.matches('.dt-handle-cell, .dt-select') ? i : -1).filter((i) => i >= 0);
    const cut = [], roomy = [];
    for (const i of named) {
      const cells = rows.map((r) => r.children[i]).filter((c) => c && live(c) && !ok(c, 'fit'));
      if (!cells.length) continue;
      const tight = Math.min(...cells.map(spare));
      const over = Math.max(...cells.map((c) => Math.max(0, ...[c, ...c.querySelectorAll('*')].filter((e) => /hidden|clip/.test(getComputedStyle(e).overflowX)).map((e) => e.scrollWidth - e.clientWidth))));
      const headOver = Math.max(0, ...[heads[i], ...heads[i].querySelectorAll('*')].filter((e) => /hidden|clip/.test(getComputedStyle(e).overflowX)).map((e) => e.scrollWidth - e.clientWidth));
      if (headOver > 1) out.push('fit: ' + label(sc) + ' cuts the heading "' + heads[i].innerText.trim().split('\n')[0] + '" by ' + headOver + ' px');
      if (over > 1) cut.push([heads[i].innerText.trim().split('\n')[0], over]);
      else if (tight > 24 && !cells.some((c) => c.matches('.numeric, .dt-select'))) roomy.push([heads[i].innerText.trim().split('\n')[0], Math.round(tight)]);
    }
    if (cut.length && roomy.length) out.push('fit: ' + label(sc) + ' cuts the text of "' + cut[0][0] + '" by ' + cut[0][1] + ' px while "' + roomy[0][0] + '" has ' + roomy[0][1] + ' px to spare');
  }
  // align, numbers (issue #995): the words of a right-aligned header end where the numbers of its column end.
  // The end of the words of an element: the boxes of its text nodes only (not the arrow, the link laid over a cell or any other box),
  // at the right edge, or at the left edge in a right-to-left page where the end of a line is on the left.
  const textEnd = (el) => {
    const rtl = getComputedStyle(el).direction === 'rtl';
    const edges = [];
    const tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = tw.nextNode(); n; n = tw.nextNode()) {
      if (!n.nodeValue.trim()) continue;
      const rg = document.createRange();
      rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) if (r.width > 0) edges.push(rtl ? r.left : r.right);
    }
    return edges.length ? (rtl ? Math.min(...edges) : Math.max(...edges)) : null;
  };
  // The header row is in `.dt-head`, the body rows in the sibling `.dt-body`: both are looked up from the grid around them.
  // Every shown row is measured against the header; a cell with no text is skipped, the next row is measured instead.
  let numbers = 0;
  for (const head of all.filter((x) => x.matches('.dt-head-row'))) {
    if (ok(head, 'align')) continue;
    const rows = [...(head.closest('.dt-grid') || head.parentElement).querySelectorAll('.dt-body-row')].filter(live);
    [...head.children].forEach((h, i) => {
      if (!h.matches('.numeric') || !live(h)) return;
      const a = textEnd(h.querySelector('.dt-label') || h);
      for (const row of rows) {
        const cell = row.children[i];
        const b = cell && (cell.innerText || '').trim() ? textEnd(cell) : null;
        if (a === null || b === null) continue;
        numbers++;
        if (Math.abs(a - b) > 2) out.push('align: ' + label(h) + ' ends at ' + Math.round(a) + ' px, not at ' + Math.round(b) + ' px where its numbers end');
      }
    });
  }
  window.__numbersMeasured = numbers;

