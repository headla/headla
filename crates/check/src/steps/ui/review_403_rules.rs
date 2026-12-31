//! The measured rules of the look review of issue #403, run by the `ui-review-403` step (`review_403.rs`) in the components gallery
//! at 1440 and 390 px. A file of its own because the step and its rules together would pass 300 lines.
//!
//! Every text-like control of the issue (text, the typed text boxes, text area, number, password, code, file) stands in a form field:
//! a 14 px label of one weight and one colour, a description between the label and the box, the box filling its column (so every
//! control of one column has one width), and the message 4 px under the box in 12 px text. Each box is 36 px high (at least 44 px on
//! a phone) with 14 px text (16 px on a phone, so the phone does not zoom in); the dots of a password are drawn at 16 px at every
//! width. An empty box shows a hint of what to type. The steppers of a number box stand beside
//! each other at the box's end, the decrease before the increase, each behind a line and as high as the box: 32 px wide, 44 px on a
//! phone (issue #270), with the error colour on the lines when the number is wrong. The code boxes are square, 10 px apart (8 px on a phone), with a drawn (never written)
//! mark in each empty box. The prompt of an empty file field has the colour of a hint. Disabled controls share one background and one dimmed
//! text colour, and a focused control has the accent border. The loading indicator starts under its caption, and key caps sit on
//! their sentence's line.

/// The rules: a JavaScript expression whose value is the list of the rules broken, empty when all hold.
pub const RULES: &str = r#"(() => {
  const out = [], phone = innerWidth <= 600, near = (a, b, d = 1) => Math.abs(a - b) <= d;
  const q = t => document.querySelector(`[data-testid=${t}]`) || document.querySelector(`[data-testid=${t}-0]`);
  const rect = e => e.getBoundingClientRect(), css = e => getComputedStyle(e);
  const boxOf = e => e.matches('.pin-box') ? e : e.closest('.field-box, .drop-zone, .pin') || e;
  const boxes = ['g-text', 'g-text-empty', 'g-text-error', 'g-text-disabled', 'g-email', 'g-url', 'g-tel', 'g-search', 'g-number',
    'g-number-decimal', 'g-number-disabled', 'g-number-readonly', 'g-number-invalid', 'g-password', 'g-password-invalid',
    'g-password-disabled', 'g-password-blank', 'g-file', 'g-file-disabled', 'g-file-invalid'];
  const all = [...boxes, 'g-area', 'g-textarea', 'g-textarea-invalid', 'g-textarea-disabled', 'g-pin', 'g-pin-invalid', 'g-pin-disabled'];
  const rule = (name, f) => { try { f(); } catch (x) { out.push(`${name}: ${x.message}`); } };
  rule('labels', () => {
    const labels = new Set(), gaps = [], said = [];
    for (const t of all) {
      const e = q(t); if (!e) { out.push(`${t} is missing`); continue; }
      const f = e.closest('.field'), l = f && f.firstElementChild;
      if (!l || !l.classList.contains('label')) { out.push(`${t} has no field label`); continue; }
      const s = css(l); labels.add(`${s.fontSize} ${s.fontWeight} ${s.color}`);
      const next = l.nextElementSibling; (next.classList.contains('description') ? said : gaps).push(rect(next).top - rect(l).bottom);
      if (!t.startsWith('g-pin') && !near(rect(boxOf(e)).width, rect(e.closest('.demo')).width)) out.push(`${t} does not fill its column`);
    }
    if (labels.size !== 1 || ![...labels][0].startsWith('14px 500')) out.push(`the field labels differ or are not 14 px medium: ${[...labels].join(' | ')}`);
    if (gaps.some(g => !near(g, 4))) out.push(`the gaps under the labels are ${gaps.map(g => g.toFixed(1)).join(', ')} px`);
    if (said.some(g => !near(g, said[0]))) out.push(`the gaps between labels and descriptions are ${said.map(g => g.toFixed(1)).join(', ')} px`);
  });
  rule('boxes', () => {
    for (const t of boxes) {
      const e = q(t); if (!e) continue; const h = rect(boxOf(e)).height;
      if (phone ? h < 44 : !near(h, 36)) out.push(`${t} is ${h.toFixed(1)} px high`);
      const file = t.startsWith('g-file'), i = file ? boxOf(e).querySelector('.drop-text') : e.matches('input') ? e : boxOf(e).querySelector('input');
      const size = parseFloat(css(i).fontSize), want = i.type === 'password' && i.value ? 16 : phone ? 16 : 14;
      if (size !== want) out.push(`${t} has ${size} px text`);
    }
  });
  rule('hints', () => {
    for (const t of ['g-text-empty', 'g-text-error', 'g-email', 'g-url', 'g-tel', 'g-search', 'g-number-invalid', 'g-password', 'g-textarea-invalid']) {
      const e = q(t); if (e && !e.value && !e.placeholder) out.push(`${t} is empty and has no hint`);
    }
    // One hint colour for every box, at least 4.5:1 on white.
    const tones = new Set(['g-text-empty', 'g-password', 'g-number-invalid', 'g-textarea-invalid'].map(t => getComputedStyle(q(t), '::placeholder').color));
    const lum = c => { const [r, g, b] = c.match(/[\d.]+/g).map(Number).map(v => v / 255).map(v => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
      return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    const tone = [...tones][0];
    if (tones.size !== 1 || 1.05 / (lum(tone) + 0.05) < 4.5) out.push(`the hints are ${[...tones].join(', ')}`);
  });
  rule('steppers', () => {
    const up = rect(q('g-number-up')), down = rect(q('g-number-down')), box = rect(boxOf(q('g-number'))), col = q('g-number-up').parentElement;
    const each = phone ? 44 : 32, wide = 2 * each, plain = rect(boxOf(q('g-text'))).height;
    // One look at both widths: the decrease, then the increase, beside each other, as high as the box, which is as high as every other.
    const level = near(up.top, down.top) && near(up.height, down.height) && up.height >= (phone ? 44 : box.height - 3);
    if (!level || !near(up.width, each) || !near(down.width, each) || !near(down.right, up.left) || !near(box.height, plain))
      out.push(`the steppers are ${down.width.toFixed(1)}x${down.height.toFixed(1)} and ${up.width.toFixed(1)}x${up.height.toFixed(1)} in a ${box.height} px box`);
    const lines = [...col.children].map(e => css(e).borderInlineStartWidth);
    if (lines.some(w => w !== '1px') || !near(rect(col).right, box.right - 1) || !near(rect(col).width, wide)) out.push('the steppers are not each behind a line at the right edge');
    if (rect(q('g-number')).width < box.width - wide - 4) out.push(`the value of g-number has ${rect(q('g-number')).width.toFixed(1)} px of room`);
    const bad = [...q('g-number-invalid-up').parentElement.children].map(e => css(e).borderInlineStartColor);
    if (bad.some(c => c !== css(boxOf(q('g-number-invalid'))).borderTopColor)) out.push('the lines of the steppers of a wrong number are not the error colour');
  });
  rule('messages', () => {
    for (const t of ['g-text-error', 'g-textarea-invalid', 'g-number-invalid', 'g-password-invalid', 'g-pin-invalid', 'g-file-invalid']) {
      const e = q(t), m = e && e.closest('.field')?.querySelector('.field-error, .error-text');
      if (!m) { out.push(`${t} has no message in its field`); continue; }
      const gap = rect(m).top - rect(boxOf(e)).bottom;
      if (css(m).fontSize !== '12px' || !near(gap, 4)) out.push(`the message of ${t} is ${css(m).fontSize}, ${gap.toFixed(1)} px under it`);
    }
  });
  // A message after a note under the box stands 4 px under the note, as it stands under a box.
  rule('note', () => {
    const f = q('g-text-note').closest('.field'), n = f.querySelector('.field-note'), m = f.querySelector('.error-text');
    const gap = rect(m).top - rect(n).bottom;
    if (!near(gap, 4)) out.push(`the message of g-text-note is ${gap.toFixed(1)} px under its note`);
  });
  rule('code boxes', () => {
    for (const t of ['g-pin', 'g-pin-invalid', 'g-pin-disabled']) {
      const a = rect(q(`${t}-0`)), b = rect(q(`${t}-1`)), z = rect(q(`${t}-5`)), c = rect(q(`${t}-0`).closest('.demo'));
      const f = css(q(`${t}-0`)).fontSize, gap = b.left - a.right;
      if (!near(a.width, a.height) || (phone ? a.height < 44 || !near(gap, 8) || f !== '16px' : !near(a.height, 36) || !near(gap, 10) || f !== '14px'))
        out.push(`the boxes of ${t} are ${a.width.toFixed(1)}x${a.height.toFixed(1)}, ${gap.toFixed(1)} px apart, ${f} text`);
      if (z.right > c.right + 0.5) out.push(`the boxes of ${t} reach past their column`);
    }
    // The mark of an empty box is drawn, never written: a screen reader would read a written mark in each box.
    const empty = q('g-pin-1');
    if (empty.placeholder.trim() || !css(empty).backgroundImage.includes('gradient')) out.push('an empty code box has no drawn mark, or a written one');
    if (css(q('g-pin-invalid-0')).backgroundImage !== 'none') out.push('a filled code box shows the mark of an empty one');
  });
  rule('disabled', () => {
    const off = css(q('g-text-disabled'));
    for (const [t, e] of [['g-number-disabled', q('g-number-disabled')], ['g-password-disabled', q('g-password-disabled')],
        ['g-textarea-disabled', q('g-textarea-disabled')], ['g-pin-disabled', q('g-pin-disabled-0')], ['g-file-disabled', boxOf(q('g-file-disabled'))]]) {
      if (!e) continue; const b = css(e.matches('.field-input') ? boxOf(e) : e);
      if (b.backgroundColor !== off.backgroundColor) out.push(`${t} has the background ${b.backgroundColor}, not ${off.backgroundColor}`);
      if (css(e).color !== off.color) out.push(`${t} has the text colour ${css(e).color}, not ${off.color}`);
    }
  });
  rule('file text', () => {
    const t = q('g-file').closest('.drop-zone').querySelector('.drop-text'), hint = getComputedStyle(q('g-text-empty'), '::placeholder').color;
    if (!t.classList.contains('drop-prompt') || css(t).color !== hint) out.push(`the prompt of an empty file field is ${css(t).color}, not the hint colour ${hint}`);
  });
  rule('focus', () => {
    const probe = document.createElement('i'); probe.style.color = 'var(--primary)'; document.body.append(probe);
    const accent = css(probe).color; probe.remove();
    for (const t of ['g-text-empty', 'g-area', 'g-number', 'g-password', 'g-pin-0']) {
      // The transition the step set on the box (none) is put back as it was found: clearing it let the box ease its border in again,
      // and a border read a moment later was half way between two colours (issue #553).
      const e = q(t), b = boxOf(e), was = [b.style.getPropertyValue('transition'), b.style.getPropertyPriority('transition')];
      b.style.setProperty('transition', 'none', 'important'); e.focus(); const c = css(b).borderTopColor; e.blur(); css(b).borderTopColor; b.style.setProperty('transition', ...was);
      if (c !== accent) out.push(`${t} has the border ${c} when focused, not the accent ${accent}`);
    }
  });
  rule('loader', () => {
    const lab = rect(q('loader-demo').closest('.demo').querySelector('.demo-label')), mark = rect(q('loader-demo').querySelector('svg'));
    if (!near(mark.left, lab.left) || mark.top - lab.bottom > 8) out.push(`the loading indicator is ${(mark.left - lab.left).toFixed(0)} px right of and ${(mark.top - lab.bottom).toFixed(0)} px under its caption`);
  });
  rule('key caps', () => {
    const keys = [...document.querySelectorAll('[data-testid=gallery-kbd] .kbd')], line = keys[0]?.parentElement;
    if (line) {
      const r = document.createRange(); r.selectNodeContents(line.firstChild); const tx = rect(r), mid = (tx.top + tx.bottom) / 2;
      for (const k of keys) if (!near((rect(k).top + rect(k).bottom) / 2, mid, 2) || rect(k).height > tx.height + 2) out.push(`the key cap ${k.innerText} is off its line: middle ${((rect(k).top + rect(k).bottom) / 2 - mid).toFixed(1)} px from the text's, ${rect(k).height.toFixed(1)} px tall beside ${tx.height.toFixed(1)} px of text`);
    }
  });
  return out;
})()"#;

/// The controls a mouse is moved over at 1440 px: each takes the darker border of a hovered box, the same for all, and a disabled
/// box keeps its border.
pub const HOVERED: [&str; 6] = [
    "g-text-empty",
    "g-area",
    "g-number",
    "g-password",
    "g-pin-0",
    "g-file",
];

/// The read-only controls a mouse is moved over at 1440 px: each keeps its pale border under the mouse, as a read-only text box
/// does.
pub const KEPT: [&str; 1] = ["g-number-readonly"];

/// The wrong controls a mouse is moved over at 1440 px: each keeps its error border under the mouse.
pub const WRONG: [&str; 5] = [
    "g-text-error",
    "g-textarea-invalid",
    "g-number-invalid",
    "g-pin-invalid-0",
    "g-file-invalid",
];

/// The border colour of the box of a control, by its test id: a JavaScript expression.
pub fn border_of(testid: &str) -> String {
    format!(
        "(() => {{ const e = document.querySelector('[data-testid={testid}]'); \
         return getComputedStyle(e.closest('.field-box, .drop-zone') || e).borderTopColor; }})()"
    )
}
