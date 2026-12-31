// The cards of the gallery (issue #407): the button groups have plain labels, and a description never leaves one word alone.
(k) => {
  const { faults } = k;
  const labels = [...document.querySelectorAll('[data-testid=gallery-buttons] .demo-label')].map((l) => l.innerText.trim());
  for (const l of ['With an icon', 'Danger', 'Loading']) if (!labels.includes(l)) faults.push(`the buttons have no group called ${l}`);
  if (labels.some((l) => l.includes(','))) faults.push(`a group label joins two states with a comma (${labels.join(' | ')})`);
  for (const n of document.querySelectorAll('.gallery-section > p')) {
    const w = getComputedStyle(n).textWrapStyle || getComputedStyle(n).textWrap || '';
    if (!/pretty|balance/.test(w)) { faults.push(`the description "${n.innerText.slice(0, 30)}" may leave one word alone (text-wrap ${w})`); break; }
  }
}
