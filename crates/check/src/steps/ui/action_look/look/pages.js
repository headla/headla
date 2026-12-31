// The pages of the data table (issue #407): 32 px page buttons 8 px apart, named arrow buttons, the current page marked, and a
// faded previous button on the first page.
(k) => {
  const { faults, q, box, want, near } = k;
  const t = q('[data-testid=gallery-table]'); if (!t) return;
  const pages = [...t.querySelectorAll('[data-testid=pagination] .page-btn')];
  if (pages.length < 3) { faults.push('the table shows no pages'); return; }
  for (const b of pages) { near('a page button width', box(b).width, 32); near('a page button height', box(b).height, 32); }
  near('the room between page buttons', box(pages[1]).left - box(pages[0]).right, 8);
  for (const [b, n] of [[pages[0], 'previous'], [pages[pages.length - 1], 'next']]) {
    if (!b.getAttribute('aria-label')) faults.push(`the ${n} page button has no name`);
    if (!b.querySelector('svg')) faults.push(`the ${n} page button has no arrow icon`);
  }
  const on = t.querySelector('.page-btn.active');
  if (!on || on.getAttribute('aria-current') !== 'page') faults.push('the page shown is not marked as the current page');
  const off = t.querySelector('.page-btn:disabled');
  if (off) { want('a disabled page button opacity', getComputedStyle(off).opacity, '0.4'); want('a disabled page button pointer', getComputedStyle(off).cursor, 'not-allowed'); }
  else faults.push('the first page shows no disabled previous button');
}
