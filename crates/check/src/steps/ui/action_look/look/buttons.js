// Buttons (issue #407): the variants, disabled, the room between them, the small one, the one with an icon and the loading one.
(k) => {
  const { faults, g, box, tok, clear, want, near, need, between, groups, disabled, VARIANTS } = k;
  const tops = new Set();
  for (const v of VARIANTS) {
    const e = need(`g-btn-${v}`); if (!e) continue;
    const s = getComputedStyle(e);
    near(`${v} button height`, box(e).height, 36);
    near(`${v} button side room`, parseFloat(s.paddingInlineStart), 18);
    want(`${v} button text`, `${s.fontSize} ${s.fontWeight}`, '14px 600');
    tops.add(Math.round(box(e).top));
    want(`${v} button corners`, s.borderTopLeftRadius, '8px');
    disabled(`g-btn-${v}-disabled`);
  }
  if (tops.size > 1) faults.push(`the buttons of one row start at ${[...tops].join(', ')}`);
  if (g('g-btn-filled') && g('g-btn-light')) near('the room between two buttons of a row', between(g('g-btn-filled'), g('g-btn-light')), 16);
  if (g('g-btn-default')) want('the default button frame', getComputedStyle(g('g-btn-default')).borderTopColor, tok('--gray-4'));
  if (g('g-btn-subtle')) want('the subtle button words', getComputedStyle(g('g-btn-subtle')).color, tok('--primary-text'));
  groups('buttons', ['g-btn-sm', 'g-btn-icon', 'g-btn-danger', 'g-btn-loading']);
  const busy = need('g-btn-loading');
  if (busy) want('the loading button ground', getComputedStyle(busy).backgroundColor, tok('--primary'));
  if (busy && (!busy.querySelector('.spinner') || busy.getAttribute('aria-busy') !== 'true')) faults.push('the loading button has no turning ring or is not marked busy');
  const o = need('g-btn-outline'), os = o && getComputedStyle(o);
  if (o && !clear(os.backgroundColor)) faults.push(`the outline button has a ground (${os.backgroundColor})`);
  if (o) { want('the outline button frame', os.borderTopColor, tok('--primary')); want('the outline button words', os.color, tok('--primary')); }
  const f = need('g-btn-filled');
  if (f) want('the filled button ground', getComputedStyle(f).backgroundColor, tok('--primary'));
  const sm = need('g-btn-sm');
  if (sm) { near('small button height', box(sm).height, 30); near('small button side room', parseFloat(getComputedStyle(sm).paddingInlineStart), 14); want('small button text size', getComputedStyle(sm).fontSize, '12px'); }
  const ic = need('g-btn-icon');
  if (ic) {
    const svg = ic.querySelector('svg'), label = ic.querySelector('span');
    near('the room before the icon of a button', parseFloat(getComputedStyle(ic).paddingInlineStart), 12);
    if (svg && label) near('the room between the icon and the words', box(label).left - box(svg).right, 10);
    else faults.push('the button with an icon has no icon or no words');
  }
}
