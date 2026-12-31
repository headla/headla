// The danger button (issue #407): a red ground (`--red-filled`) with words in `--on-danger`, at least 4.5:1 apart in this theme.
(k) => {
  const { faults, px, tok, want, need } = k;
  const d = need('g-btn-danger'); if (!d) return;
  const s = getComputedStyle(d);
  want('the danger button ground', s.backgroundColor, tok('--red-filled'));
  want('the danger button words', s.color, tok('--on-danger'));
  // WCAG relative luminance of an `rgb(r, g, b)` colour.
  const lum = (c) => {
    const [r, g, b] = (c.match(/[\d.]+/g) || []).slice(0, 3).map((v) => { const x = Number(v) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [a, b] = [lum(s.backgroundColor), lum(s.color)];
  const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  if (!(ratio >= 4.5)) faults.push(`the danger button words are ${px(ratio)}:1 on its ground (want at least 4.5:1)`);
}
