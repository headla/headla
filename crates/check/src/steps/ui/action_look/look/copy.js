// Copy buttons (issue #407): one height and one row, a square icon-only button with its icon in the middle, the green copied
// example, the tooltip, and labels that read as labels.
(k) => {
  const { faults, g, px, box, tok, near, need, heading, groups } = k;
  if (heading('gallery-copy') !== 'Copy button') faults.push(`the copy card is called ${heading('gallery-copy')}`);
  const ids = ['g-copy', 'g-copy-copied', 'g-copy-icon', 'g-copy-disabled'];
  const all = ids.map((id) => need(id)).filter(Boolean);
  for (const b of all) if (Math.abs(box(b).height - box(all[0]).height) > 0.5) faults.push(`${b.dataset.testid} is ${px(box(b).height)} px tall, ${all[0].dataset.testid} ${px(box(all[0]).height)}`);
  groups('the copy buttons', ids);
  const icon = g('g-copy-icon');
  if (icon) {
    const i = box(icon), v = box(icon.querySelector('svg'));
    near('the icon-only copy button width', i.width, i.height);
    near('the centre of the copy icon', v.left + v.width / 2, i.left + i.width / 2, 0.75);
  }
  const done = g('g-copy-copied');
  if (done && (getComputedStyle(done).color !== tok('--green') || !done.innerText.includes('Copied'))) faults.push('the copied example is not green or does not say Copied');
  const tip = g('g-copy-tip');
  if (!tip || tip.innerText.trim() !== 'Copy') faults.push('the icon-only copy button shows no tooltip');
  for (const l of document.querySelectorAll('[data-testid=gallery-copy] .demo-label')) if (l.innerText.includes(':')) faults.push(`the copy label "${l.innerText}" reads as a note`);
}
