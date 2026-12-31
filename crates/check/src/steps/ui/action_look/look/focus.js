// The keyboard focus (issue #407): each button, icon button, page button, copy button and close button shows a 2 px ring in
// `--focus`, 2 px outside it. Run after a real Tab, so a focus moved by script shows the ring as the keyboard's would.
(k) => {
  const { faults, q, tok, want, VARIANTS } = k;
  const ids = [...VARIANTS.map((v) => `g-btn-${v}`), ...VARIANTS.map((v) => `g-ai-${v}`), 'g-btn-sm', 'g-btn-danger', 'g-copy', 'g-copy-icon', 'g-alert-closable-close'];
  const targets = ids.map((id) => [id, q(`[data-testid=${id}]`)]);
  targets.push(['a page button', q('[data-testid=gallery-table] .page-btn:not(:disabled)')]);
  targets.push(['the close button of a message', q('[data-testid=g-note] .notification-close')]);
  const ring = tok('--focus');
  for (const [name, e] of targets) {
    if (!e) { faults.push(`${name} is missing`); continue; }
    e.focus({ preventScroll: true });
    if (document.activeElement !== e || !e.matches(':focus-visible')) { faults.push(`${name} takes no keyboard focus`); continue; }
    const s = getComputedStyle(e);
    want(`the focus ring of ${name}`, `${s.outlineStyle} ${s.outlineWidth} ${s.outlineOffset}`, 'solid 2px 2px');
    want(`the focus ring colour of ${name}`, s.outlineColor, ring);
  }
}
