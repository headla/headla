// The shared helpers of the measures (issue #407): every part gets them and pushes its faults into `faults`.
() => {
  const faults = [];
  const q = (s) => document.querySelector(s);
  const g = (id) => q(`[data-testid=${id}]`);
  const px = (v) => Math.round(parseFloat(v) * 10) / 10;
  const box = (e) => e.getBoundingClientRect();
  // A colour as the browser draws it: the ground of a probe painted with it (a token is `var(--name)`).
  const paint = (css) => { const p = document.createElement('i'); p.style.backgroundColor = css; document.body.appendChild(p); const c = getComputedStyle(p).backgroundColor; p.remove(); return c; };
  const tok = (name) => paint(`var(${name})`);
  const clear = (c) => c === 'rgba(0, 0, 0, 0)' || c === 'transparent';
  const want = (what, got, exp) => { if (got !== exp) faults.push(`${what} is ${got} (want ${exp})`); };
  const near = (what, got, exp, slack = 0.6) => { if (Math.abs(got - exp) > slack) faults.push(`${what} is ${px(got)} (want ${exp})`); };
  const need = (id) => { const e = g(id); if (!e) faults.push(`${id} is missing`); return e; };
  const between = (a, b) => box(b).left - box(a).right;
  const heading = (id) => (q(`[data-testid=${id}] .card-title`) || {}).innerText;
  const demoOf = (e) => e.closest('.demo');
  const centreY = (e) => box(e).top + box(e).height / 2;
  // Demos set side by side as groups of one row: their labels on one line and no wide gap between two groups.
  const groups = (what, ids) => {
    const demos = ids.map((id) => need(id)).filter(Boolean).map(demoOf);
    for (let i = 1; i < demos.length; i++) {
      if (Math.abs(box(demos[i]).top - box(demos[0]).top) > 1) faults.push(`${what}: the group of ${ids[i]} starts at ${px(box(demos[i]).top)}, not on the row of ${ids[0]} (${px(box(demos[0]).top)})`);
      else if (between(demos[i - 1], demos[i]) > 48.5) faults.push(`${what}: ${px(between(demos[i - 1], demos[i]))} px between two groups (want at most 48)`);
    }
  };
  // A disabled control looks the same in every variant: a grey ground, dark grey words (4.5:1), a light frame and no fading (issue #269 review).
  const disabled = (id) => {
    const e = need(id); if (!e) return;
    const s = getComputedStyle(e);
    want(`${id} ground`, s.backgroundColor, tok('--gray-2'));
    want(`${id} words`, s.color, tok('--gray-6'));
    want(`${id} frame`, s.borderTopColor, tok('--gray-3'));
    want(`${id} opacity`, s.opacity, '1');
    want(`${id} pointer`, s.cursor, 'not-allowed');
  };
  const VARIANTS = ['filled', 'light', 'outline', 'subtle', 'default'];
  return { faults, q, g, px, box, paint, tok, clear, want, near, need, between, heading, demoOf, centreY, groups, disabled, VARIANTS };
}
