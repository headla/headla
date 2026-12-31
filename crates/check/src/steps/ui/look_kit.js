// The helpers the look scripts measure with (issue #530), written once: `kit(out)` gives them, and `want` and `same` add a fault to
// `out` as a sentence. A computed colour is rgb(0-255) or, from color-mix, color(srgb 0-1).
(out) => {
  const q = (s) => document.querySelector(s), cs = (e, p) => getComputedStyle(e, p), px = (v) => parseFloat(v) || 0;
  const near = (a, b, t = 1) => Math.abs(a - b) <= t;
  const probe = (prop, value) => { const p = document.createElement('i'); p.style[prop] = value; document.body.append(p); const c = cs(p)[prop]; p.remove(); return c; };
  const token = (name) => probe('color', `var(${name})`), bg = (name) => probe('backgroundColor', `var(${name})`);
  const shadow = (name) => probe('boxShadow', `var(${name})`);
  const want = (what, got, expect, t = 0.5) => { if (!near(got, expect, t)) out.push(`${what} is ${Math.round(got * 10) / 10} px, not ${expect}`); };
  const same = (what, got, expect) => { if (got !== expect) out.push(`${what} is ${got}, not ${expect}`); };
  const box = (e) => e.getBoundingClientRect();
  // The box of the words of an element (not of its padding).
  const words = (e) => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect(); };
  const lum = (c) => { const k = c.startsWith('color(') ? 1 : 255; const [r, g, b] = c.match(/[\d.]+/g).map(Number).map((v) => { v /= k; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
  return { q, cs, px, near, token, bg, shadow, want, same, box, words, lum, ratio };
}
