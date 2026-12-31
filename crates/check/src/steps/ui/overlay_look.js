// The measured look of the overlays in the components gallery (issue #406), one part at a time: the faults found, as sentences
// (none: an empty list). `part` names what is open: "menu", "menu-hover-disabled" (the pointer over its disabled item), "popover",
// "tooltip", "modal", "drawer", or at 390 px "phone-menu", "phone-popover", "phone-tooltip" and "phone-modal".
(part, kit) => {
  const out = [], { q, cs, px, near, token, bg, shadow, want, same, box, words, lum, ratio } = kit(out);
  const meets = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  // An open overlay covers no label or button of the gallery but its own, and stays inside the card of its demo.
  const clear = (what, el, own) => {
    const r = box(el), card = own.closest('.card');
    if (card && r.bottom > box(card).bottom + 1) out.push(`${what} runs ${Math.round(r.bottom - box(card).bottom)} px past the bottom of its card`);
    if (card && (r.left < box(card).left - 1 || r.right > box(card).right + 1)) out.push(`${what} runs past the side of its card`);
    for (const o of document.querySelectorAll('.gallery .demo-label, .gallery .demo > .btn, .gallery .card-title, .gallery .card > p')) {
      if (o !== own && !el.contains(o) && box(o).height > 0 && meets(r, box(o))) out.push(`${what} covers "${o.innerText.trim().slice(0, 40)}"`);
    }
  };
  const lifted = (what, el) => same(`the shadow of ${what}`, cs(el).boxShadow, shadow('--shadow-dropdown'));
  const text = (what, el, size, line) => { want(`the text of ${what}`, px(cs(el).fontSize), size); want(`the line height of ${what}`, px(cs(el).lineHeight), line); };
  const menu = () => {
    const m = q('[data-testid=g-menu]'), s = cs(m);
    want('the space inside the menu', px(s.paddingTop), 4);
    want('the corner of the menu', px(s.borderTopLeftRadius), 8);
    want('the width of the menu', box(m).width, 220);
    same('the border of the menu', s.borderTopColor, token('--gray-2'));
    lifted('the menu', m);
    for (const i of m.querySelectorAll('.menu-item')) {
      const c = cs(i), name = i.innerText.trim();
      want(`the text of the item ${name}`, px(c.fontSize), 14);
      want(`the space before the item ${name}`, px(c.paddingInlineStart), 12);
      want(`the corner of the item ${name}`, px(c.borderTopLeftRadius), 8);
      if (i.disabled) {
        same(`the colour of the disabled item ${name}`, c.color, token('--gray-5'));
        same(`the colour of the icon of the disabled item ${name}`, cs(i.querySelector('.menu-item-icon')).color, token('--gray-5'));
        if (!near(px(c.opacity), 0.6, 0.01)) out.push(`the disabled item ${name} has opacity ${c.opacity}, not 0.6`);
      }
    }
    for (const l of m.querySelectorAll('.menu-label')) {
      const c = cs(l);
      want(`the text of the menu heading ${l.innerText}`, px(c.fontSize), 12);
      same(`the weight of the menu heading ${l.innerText}`, c.fontWeight, '600');
      const r = ratio(c.color, s.backgroundColor);
      if (r < 4.5 || r > 7) out.push(`the menu heading ${l.innerText} is ${r.toFixed(2)}:1 on the menu, not a dimmed grey between 4.5 and 7:1`);
    }
    const sep = m.querySelector('.menu-sep');
    want('the line between the groups', box(sep).height, 1);
    same('the colour of the line between the groups', cs(sep).backgroundColor, bg('--gray-2'));
    const above = box(sep).top - words(sep.previousElementSibling).bottom, below = words(sep.nextElementSibling).top - box(sep).bottom;
    if (!near(above, below, 2)) out.push(`the line between the groups has ${Math.round(above)} px of space above it and ${Math.round(below)} px below`);
    clear('the menu', m, q('[data-testid=g-menu-open]'));
    return out;
  };
  const dialog = (what, d) => {
    const head = d.querySelector('.modal-head'), title = head.querySelector('h2'), close = head.querySelector('button');
    const p = d.querySelector('.modal-body > p'), foot = d.querySelector('.modal-foot');
    // One weight for every dialog and sheet: the title is the heading of what the overlay asks or holds (#1786).
    same(`the weight of the title of ${what}`, cs(title).fontWeight, '600');
    want(`the title of ${what}`, px(cs(title).fontSize), 16);
    text(what, p, 14, 20.3);
    want(`the space between the text and the buttons of ${what}`, box(foot.querySelector('.btn')).top - box(p).bottom, 16);
    const [no, yes] = foot.querySelectorAll('.btn');
    want(`the gap between the buttons of ${what}`, box(yes).left - box(no).right, 16);
    // A dialog with a field opens on its first field, even past the tabs or buttons above it; one without, on its close button.
    const field = d.querySelector('.modal-body input:not([type=hidden]):not([disabled]), .modal-body select:not([disabled]), .modal-body textarea:not([disabled])');
    const had = document.activeElement, name = had?.getAttribute('aria-label') || had?.innerText?.trim() || had?.tagName;
    if (field && had !== field) out.push(`the first field of ${what} does not have the focus when it opens ("${name}" has)`);
    if (!field && had !== close) out.push(`the close button of ${what} does not have the focus when it opens ("${name}" has)`);
    if (!field) same(`the focus ring of the close button of ${what}`, `${cs(close).outlineStyle} ${cs(close).outlineWidth} ${cs(close).outlineColor}`, `solid 2px ${token('--focus')}`);
    const size = innerWidth > 600 ? 28 : 44;
    want(`the close button of ${what}`, box(close).width, size);
    want(`the height of the close button of ${what}`, box(close).height, size);
    want(`the corner of the close button of ${what}`, px(cs(close).borderTopLeftRadius), 8);
    same(`the page under ${what}`, cs(d.parentElement).backgroundColor, 'rgba(0, 0, 0, 0.6)');
    same(`the shadow of ${what}`, cs(d).boxShadow, shadow('--shadow-xl'));
    return head;
  };
  const parts = {
    menu,
    'menu-hover-disabled'() {
      const i = q('[data-testid=g-menu] .menu-item:disabled');
      if (!i.matches(':hover')) return ['the disabled item of the menu is not under the pointer'];
      same('the background of the disabled item under the pointer', cs(i).backgroundColor, 'rgba(0, 0, 0, 0)');
      return out;
    },
    popover() {
      const el = q('[data-testid=g-popover]'), s = cs(el);
      want('the space above the popover text', px(s.paddingTop), 12);
      want('the space before the popover text', px(s.paddingInlineStart), 16);
      want('the corner of the popover', px(s.borderTopLeftRadius), 8);
      same('the border of the popover', s.borderTopColor, token('--gray-2'));
      text('the popover', el.querySelector('p'), 14, 20.3);
      lifted('the popover', el);
      clear('the popover', el, q('[data-testid=g-popover-open]'));
      return out;
    },
    tooltip() {
      const t = q('#g-tooltip'), s = cs(t), target = q('[data-testid=g-tooltip-target]');
      text('the tooltip', t, 14, 21.7);
      want('the space above the tooltip text', px(s.paddingTop), 5);
      want('the space before the tooltip text', px(s.paddingInlineStart), 10);
      want('the corner of the tooltip', px(s.borderTopLeftRadius), 8);
      same('the colour of the tooltip', s.backgroundColor, bg('--gray-8'));
      same('the shadow of the tooltip', s.boxShadow, 'none');
      if (box(t).bottom > box(target).top + 1) out.push('the tooltip covers the button it is about');
      // The button under the pointer has the hover tint every default button of the admin has, nothing of its own.
      const plain = document.createElement('button'); plain.className = 'btn btn-default'; target.after(plain);
      const tint = cs(plain).backgroundColor; plain.remove();
      if (cs(target).backgroundColor !== bg('--gray-0') || tint !== bg('--surface')) out.push(`the button under the pointer is ${cs(target).backgroundColor} (a default button at rest: ${tint}), not the hover tint ${bg('--gray-0')}`);
      clear('the tooltip', t, target);
      return out;
    },
    modal() {
      const d = q('[data-testid=g-modal]'), head = dialog('the dialog', d);
      if (box(head).height < 59.5) out.push(`the head of the dialog is ${Math.round(box(head).height)} px high, not at least 60`);
      want('the space before the title of the dialog', px(cs(head).paddingInlineStart), 16);
      want('the space under the text of the dialog', px(cs(d.querySelector('.modal-body')).paddingBottom), 16);
      want('the corner of the dialog', px(cs(d).borderTopLeftRadius), 8);
      want('the space above the dialog', box(d).top, innerHeight * 0.05, 1.5);
      const close = head.querySelector('button');
      // The bordered close button ends where the content ends: 16 px from the edge, as the title starts 16 px from the other (#459).
      if (!near(box(close).right, box(head).right - 16, 1.5)) out.push(`the close button is ${Math.round(box(head).right - box(close).right)} px from the dialog's right edge, not 16`);
      if (cs(close).borderTopWidth === '0px') out.push('the close button of the dialog has no border');
      return out;
    },
    drawer() {
      const d = q('[data-testid=g-drawer]'), head = dialog('the sheet', d);
      want('the right edge of the sheet', box(d).right, innerWidth);
      want('the height of the sheet', box(d).height, innerHeight);
      want('the space before the title of the sheet', px(cs(head).paddingInlineStart), 16);
      want('the space before the text of the sheet', px(cs(d.querySelector('.modal-body')).paddingInlineStart), 16);
      return out;
    },
    'phone-menu'() {
      for (const e of document.querySelectorAll('[data-testid=g-menu] .menu-item')) if (box(e).height < 43.5) out.push(`the menu item "${e.innerText.trim()}" is ${Math.round(box(e).height)} px high, under 44`);
      clear('the menu', q('[data-testid=g-menu]'), q('[data-testid=g-menu-open]'));
      return out;
    },
    'phone-popover'() { clear('the popover', q('[data-testid=g-popover]'), q('[data-testid=g-popover-open]')); return out; },
    'phone-tooltip'() { clear('the tooltip', q('#g-tooltip'), q('[data-testid=g-tooltip-target]')); return out; },
    'phone-modal'() {
      const d = q('[data-testid=g-modal]');
      dialog('the dialog', d);
      if (box(d).width >= innerWidth - 1) out.push('the dialog fills the width of the phone, not a card over the dimmed page');
      if (!['clip', 'hidden'].includes(cs(d).overflowY) || px(cs(d).borderBottomLeftRadius) !== 8) out.push('the bottom corners of the dialog card are not rounded over its footer');
      if (box(d).height > innerHeight / 2) out.push(`the short dialog is ${Math.round(box(d).height)} px high, more than half the window`);
      return out;
    },
  };
  return parts[part]() || out;
}
