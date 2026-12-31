// Messages (issue #407): room, corners, no frame, a shadow, the 6 px bar, a 28 px close button the keyboard reaches, the title over
// dimmed words, a red bar for an error, and the samples stacked as in the corner.
(k) => {
  const { faults, g, box, tok, want, near, need } = k;
  for (const id of ['g-note', 'g-note-error']) {
    const n = need(id); if (!n) continue;
    const s = getComputedStyle(n), b = getComputedStyle(n, '::before');
    want(`${id} room`, `${s.paddingTop} ${s.paddingInlineEnd} ${s.paddingBottom} ${s.paddingInlineStart}`, '10px 10px 10px 22px');
    want(`${id} corners`, s.borderTopLeftRadius, '8px');
    want(`${id} frame`, s.borderTopWidth, '0px');
    if (s.boxShadow === 'none') faults.push(`${id} has no shadow`);
    want(`${id} bar`, `${b.width} ${b.insetInlineStart} ${b.top}`, '6px 4px 8px');
    const close = n.querySelector('.notification-close');
    if (!close) faults.push(`${id} has no close button`);
    else {
      near(`${id} close button`, box(close).width, 28); near(`${id} close button height`, box(close).height, 28);
      if (close.tabIndex < 0 || close.closest('[aria-hidden=true]') || !close.getAttribute('aria-label')) faults.push(`the close button of ${id} is out of the tab order, hidden from screen readers or has no name`);
    }
    const title = n.querySelector('.notification-title'), text = n.querySelector('.notification-text');
    if (title && text) {
      want(`${id} title`, `${getComputedStyle(title).fontSize} ${getComputedStyle(title).fontWeight}`, '14px 600');
      want(`${id} text colour under a title`, getComputedStyle(text).color, tok('--gray-6'));
    } else faults.push(`${id} lacks its title or text`);
  }
  const e = g('g-note-error');
  if (e) want('the bar of an error', getComputedStyle(e, '::before').backgroundColor, tok('--red'));
  // The sample messages are stacked as in the corner: one left edge, one width, one under the other.
  const stack = ['g-note', 'g-note-error', 'g-note-plain'].map((id) => g(id)).filter(Boolean);
  for (let i = 1; i < stack.length; i++) {
    if (Math.abs(box(stack[i]).left - box(stack[0]).left) > 1 || Math.abs(box(stack[i]).width - box(stack[0]).width) > 1 || box(stack[i]).top < box(stack[i - 1]).bottom) faults.push('the sample messages are not stacked');
  }
}
