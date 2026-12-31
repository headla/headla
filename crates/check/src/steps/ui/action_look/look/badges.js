// Badges (issue #407): 20 px high with round ends in every variant, the sizes, one dot badge, and the default badge's own look.
(k) => {
  const { faults, g, box, tok, clear, want, near, need, between } = k;
  for (const v of ['filled', 'light', 'outline', 'dot', 'default']) {
    const e = need(`g-badge-${v}`); if (!e) continue;
    const s = getComputedStyle(e);
    near(`${v} badge height`, box(e).height, 20);
    near(`${v} badge side room`, parseFloat(s.paddingInlineStart), 10);
    if (parseFloat(s.borderTopLeftRadius) < 10) faults.push(`${v} badge corners are ${s.borderTopLeftRadius} (want round ends)`);
  }
  const f = g('g-badge-filled');
  if (f) { want('the filled badge ground', getComputedStyle(f).backgroundColor, tok('--primary')); want('the filled badge words', getComputedStyle(f).color, tok('--on-primary')); }
  const o = g('g-badge-outline');
  if (o) { want('the outline badge frame', getComputedStyle(o).borderTopColor, tok('--primary')); want('the outline badge words', getComputedStyle(o).color, tok('--primary-text')); }
  if (o && !clear(getComputedStyle(o).backgroundColor)) faults.push('the outline badge has a ground');
  if (g('g-badge-filled') && g('g-badge-light')) near('the room between two badges', between(g('g-badge-filled'), g('g-badge-light')), 16);
  const [bs, bl] = [need('g-badge-sm'), need('g-badge-lg')];
  if (bs) near('a small badge height', box(bs).height, 18);
  if (bl) near('a large badge height', box(bl).height, 26);
  const dots = document.querySelectorAll('[data-testid=gallery-badges] .badge.with-dot');
  if (dots.length !== 1) faults.push(`${dots.length} dot badges in the gallery (want one, in Variants)`);
  const d = g('g-badge-dot');
  if (d) {
    near('the dot of the dot badge', parseFloat(getComputedStyle(d, '::before').width), 6); want('the dot badge ground', getComputedStyle(d).backgroundColor, tok('--surface'));
    want('the dot badge frame', getComputedStyle(d).borderTopColor, tok('--gray-4'));
  }
  const n = g('g-badge-default');
  // The default badge has a look of its own: a grey ground, no frame (the dot badge is the white one with a frame).
  if (n) { want('the default badge ground', getComputedStyle(n).backgroundColor, tok('--gray-1')); if (!clear(getComputedStyle(n).borderTopColor)) faults.push('the default badge has a frame'); }
}
