// At 390 px (issue #407) every control of these demos is a 44 px target, while the checkbox, the small button and the icon-only copy
// button keep their drawn look inside it.
(k) => {
  const { faults, q, g, px, box, clear, near } = k;
  const sel = ['gallery-buttons', 'gallery-action-icons', 'gallery-copy', 'gallery-table'].map((s) => `[data-testid=${s}] button:not([disabled])`).join(',');
  for (const b of document.querySelectorAll(sel)) {
    const r = box(b);
    if (r.width > 0 && (r.height < 43.5 || r.width < 43.5)) faults.push(`${b.dataset.testid || b.getAttribute('aria-label') || b.innerText.trim()} is ${px(r.width)}x${px(r.height)} at 390 px`);
  }
  // A chosen row's checkbox fills its small box, not the whole 44 px target around it.
  const ticked = q('[data-testid=gallery-table] .dt-check[aria-checked=true]');
  if (!ticked) faults.push('the table shows no ticked checkbox');
  else if (!clear(getComputedStyle(ticked).backgroundColor)) faults.push(`a ticked checkbox fills its whole target (${getComputedStyle(ticked).backgroundColor})`);
  // The small button keeps its small look; its 44 px target is room around the drawn button.
  const sm = g('g-btn-sm');
  if (sm) { const s = getComputedStyle(sm), drawn = box(sm).height - parseFloat(s.borderTopWidth) - parseFloat(s.borderBottomWidth); near('the drawn small button at 390 px', drawn, 30); }
  // In the table's toolbar the search box and the Columns button share one row, so they are drawn at one height.
  const search = q('[data-testid=gallery-table] .dt-toolbar input'), cols = q('[data-testid=gallery-table] [data-testid=columns-menu]');
  if (search && cols) {
    const s = getComputedStyle(cols), drawn = box(cols).height - parseFloat(s.borderTopWidth) - parseFloat(s.borderBottomWidth);
    near('the drawn Columns button beside the search box at 390 px', drawn, box(search).height);
  }
  const ic = g('g-copy-icon');
  if (ic) near('the icon-only copy button width at 390 px', box(ic).width, box(ic).height);
  for (const n of document.querySelectorAll('[data-testid=gallery-notifications] .notification-close')) {
    const r = box(n); if (r.height < 43.5) faults.push(`a close button of a message is ${px(r.width)}x${px(r.height)} at 390 px`);
  }
}
