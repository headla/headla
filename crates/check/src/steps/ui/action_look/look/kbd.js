// Keyboard keys (issue #407): small semibold fixed-width words on a light ground, a thicker bottom frame, inside normal text.
(k) => {
  const { faults, px, box, tok, want, need, heading } = k;
  const e = need('g-kbd'); if (!e) return;
  const s = getComputedStyle(e);
  if (heading('gallery-kbd') !== 'Keyboard key') faults.push(`the key card is called ${heading('gallery-kbd')}`);
  want('a key text', `${s.fontSize} ${s.fontWeight}`, '11px 600');
  if (parseFloat(getComputedStyle(e.parentElement).fontSize) < 14.5) faults.push('the sentence around the keys is small text');
  if (box(e).height > 22.5) faults.push(`a key is ${px(box(e).height)} px tall (want 22 at most)`);
  if (!/mono/i.test(s.fontFamily)) faults.push(`a key is not in the fixed-width face (${s.fontFamily})`);
  want('a key ground', s.backgroundColor, tok('--gray-0'));
  want('a key frame', s.borderTopColor, tok('--gray-3'));
  want('a key frame widths', `${s.borderTopWidth} ${s.borderBottomWidth}`, '1px 3px');
  want('a key words', s.color, tok('--gray-7'));
}
