// The data table (issue #407): sample names, row height, sort arrows, dividers, column widths, the toolbar, the bulk bar, headings
// and the chosen row.
(k) => {
  const { faults, px, box, tok, clear, want, need, between, heading } = k;
  const t = need('gallery-table'); if (!t) return;
  if (heading('gallery-table') !== 'Data table') faults.push(`the table card is called ${heading('gallery-table')}`);
  const names = [...t.querySelectorAll('[data-testid=g-table] .dt-body-row')].map((r) => (r.querySelector('.dt-cell:not(.dt-select)') || r).innerText.trim());
  if (new Set(names).size !== names.length || names.some((n) => /\d/.test(n))) faults.push(`the sample names repeat or carry numbers (${names.slice(0, 3).join(', ')})`);
  const row = t.querySelector('.dt-body-row');
  if (row && box(row).height > 40.5) faults.push(`a row is ${px(box(row).height)} px tall (want 40 at most)`);
  for (const a of t.querySelectorAll('.dt-sort .dt-arrow')) if (getComputedStyle(a).opacity === '0') { faults.push('a sortable heading shows no sort arrow'); break; }
  for (const h of t.querySelectorAll('.dt-handle')) if (!clear(getComputedStyle(h, '::after').backgroundColor)) { faults.push('a column divider shows without the pointer'); break; }
  for (const c of t.querySelectorAll('[data-testid=g-table] .dt-head-row .dt-th')) if (box(c).width > box(c.parentElement).width / 2) faults.push(`the ${c.innerText.trim()} column takes over half the width`);
  const size = t.querySelector('[data-testid=page-size]');
  if (size && !size.innerText.includes('10 per page')) faults.push(`the page size says ${size.innerText.trim()}`);
  const search = t.querySelector('.dt-toolbar input[type=search]');
  if (!search || search.placeholder !== 'Search') faults.push('the table toolbar has no Search box');
  const [count, archive, exp, clr] = ['bulk-count', 'bulk-archive', 'bulk-export', 'bulk-clear'].map((id) => t.querySelector(`[data-testid=${id}]`));
  if (!count || !archive || !exp || !clr) faults.push('the bulk bar lacks its count, Archive, Export or Clear selection');
  else {
    const cs = getComputedStyle(count);
    want('the bulk count size', cs.fontSize, getComputedStyle(archive).fontSize); want('the bulk count colour', cs.color, getComputedStyle(document.body).color);
    if (parseFloat(cs.fontWeight) > 500) faults.push(`the bulk count is weight ${cs.fontWeight}`);
    if (!!archive.querySelector('svg') !== !!exp.querySelector('svg')) faults.push('one bulk button has an icon and the other has none');
    want('the export button', exp.innerText.trim(), 'Export');
    if (clear(getComputedStyle(clr).borderTopColor)) faults.push('Clear selection has no frame');
    if (between(exp, clr) > 16.5) faults.push(`Clear selection is ${px(between(exp, clr))} px after Export`);
  }
  const th = t.querySelector('.dt-th');
  if (th) { want('a column heading weight', getComputedStyle(th).fontWeight, '700'); want('a column heading colour', getComputedStyle(th).color, tok('--gray-9')); }
  const sel = t.querySelector('.dt-body-row.selected');
  if (sel) want('a chosen row ground', getComputedStyle(sel).backgroundColor, tok('--primary-light')); else faults.push('the table shows no chosen row');
}
