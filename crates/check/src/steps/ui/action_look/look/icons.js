// Icon buttons (issue #407): a 28 px square with a 16 px icon and a name in every variant, disabled, and the sizes row.
(k) => {
  const { faults, g, box, tok, want, near, need, between, demoOf, disabled, VARIANTS } = k;
  for (const v of VARIANTS) {
    const e = need(`g-ai-${v}`); if (!e) continue;
    near(`${v} icon button width`, box(e).width, 28); near(`${v} icon button height`, box(e).height, 28);
    const svg = e.querySelector('svg');
    if (svg) near(`${v} icon button icon`, box(svg).width, 16); else faults.push(`${v} icon button has no icon`);
    if (!e.getAttribute('aria-label')) faults.push(`${v} icon button has no name`);
    want(`${v} icon button corners`, getComputedStyle(e).borderTopLeftRadius, '8px');
    disabled(`g-ai-${v}-disabled`);
  }
  if (g('g-ai-filled') && g('g-ai-light')) near('the room between two icon buttons', between(g('g-ai-filled'), g('g-ai-light')), 16);
  if (g('g-ai-default')) want('the default icon button frame', getComputedStyle(g('g-ai-default')).borderTopColor, tok('--gray-4'));
  const lg = need('g-ai-lg'), sm = need('g-ai-sm');
  if (lg) near('large icon button', box(lg).width, 34);
  if (sm) { near('small icon button width', box(sm).width, 22); near('small icon button height', box(sm).height, 22); }
  if (lg && sm && demoOf(lg) !== demoOf(sm)) faults.push('the small and the large icon buttons are not in one sizes row');
}
