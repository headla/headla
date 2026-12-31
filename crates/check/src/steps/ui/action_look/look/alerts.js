// Alerts (issue #407): room, corners, a coloured bold title after a 20 px icon, one height per row, and the closable one's button.
(k) => {
  const { faults, q, g, px, box, tok, want, near, need, centreY } = k;
  for (const [id, sel, colour] of [['the information alert', '[data-testid=g-alert-info]', '--blue'], ['the error alert', '[data-testid=g-alert-error-box] .alert', '--red']]) {
    const a = q(sel); if (!a) { faults.push(`${id} is missing`); continue; }
    const s = getComputedStyle(a);
    near(`${id} room`, parseFloat(s.paddingTop), 16); near(`${id} side room`, parseFloat(s.paddingInlineStart), 16);
    want(`${id} corners`, s.borderTopLeftRadius, '8px');
    const title = a.querySelector('.alert-title'), icon = a.querySelector('.alert-icon svg'), msg = a.querySelector('.alert-message');
    if (!title || !icon || !msg) { faults.push(`${id} lacks its title, icon or message`); continue; }
    want(`${id} title`, `${getComputedStyle(title).fontWeight} ${getComputedStyle(title).color}`, `700 ${tok(colour)}`);
    near(`${id} icon`, box(icon).width, 20);
    near(`${id} room after the icon`, box(title).left - box(icon).right, 16);
    want(`${id} message size`, getComputedStyle(msg).fontSize, '14px');
  }
  const info = g('g-alert-info'), err = q('[data-testid=g-alert-error-box] .alert'), warn = g('g-alert-warning');
  if (info) want('the information alert ground', getComputedStyle(info).backgroundColor, tok('--primary-light-hover'));
  if (err) want('the error alert ground', getComputedStyle(err).backgroundColor, tok('--red-light-hover'));
  for (const a of [err, warn]) if (a && info && Math.abs(box(a).top - box(info).top) < 1 && Math.abs(box(a).height - box(info).height) > 1) faults.push(`two alerts of one row are ${px(box(info).height)} and ${px(box(a).height)} px tall`);
  const closable = need('g-alert-closable'), x = g('g-alert-closable-close');
  if (closable && !x) faults.push('the closable alert has no close button');
  else if (x) {
    want('the close button of a red alert', getComputedStyle(x).color, tok('--red'));
    if (Math.abs(centreY(x) - centreY(closable.querySelector('.alert-title'))) > 4) faults.push('the close button is not on the line of the title');
    if (box(closable).right - box(x).right > 16.5) faults.push('the close button is not at the end of the alert');
    if (!x.getAttribute('aria-label')) faults.push('the close button of an alert has no name');
  }
}
