// The measured look of the navigation in the components gallery and the shell (issue #406): the faults found, as sentences (none: an
// empty list). `part` names what is measured: "static" (tabs, breadcrumbs, header, sidebar), "hover-tab", "hover-crumb", "hover-nav"
// (the pointer over a link of the sidebar that is not chosen, on a list page whose breadcrumbs are measured too), "hover-nav-active" (over the chosen one) or "phone" (390 px).
(part, kit) => {
  const out = [], { q, cs, px, near, token, bg, want, same, box, words, ratio } = kit(out);
  const tabs = () => {
    const row = q('[data-testid=g-tabs]'), list = [...row.querySelectorAll('.tab-btn')];
    const line = cs(row).boxShadow;
    if (!line.includes(token('--gray-3')) || !/-2px/.test(line)) out.push(`the line under the tabs is "${line}", not 2 px of the border grey`);
    const hs = list.map((t) => Math.round(box(t).height));
    if (new Set(hs).size !== 1) out.push(`the tabs are ${hs.join(', ')} px high`);
    for (const t of list) {
      const name = t.innerText;
      want(`the text of the tab ${name}`, px(cs(t).fontSize), 14);
      same(`the weight of the tab ${name}`, cs(t).fontWeight, '400');
      want(`the space above the tab ${name}`, px(cs(t).paddingTop), 10);
      want(`the space after the word of the tab ${name}`, px(cs(t).paddingInlineEnd), px(cs(t).paddingInlineStart));
      const w = words(t), b = box(t);
      if (!near(w.left + w.width / 2, b.left + b.width / 2, 1)) out.push(`the word of the tab ${name} is not centred over its mark`);
      if (!near(b.bottom, box(row).bottom)) out.push(`the tab ${name} ends ${Math.round(box(row).bottom - b.bottom)} px above the line`);
    }
    if (innerWidth > 600) want('the space before the word of the first tab', px(cs(list[0]).paddingInlineStart), 16);
    const on = row.querySelector('[aria-selected=true]'), mark = cs(on, '::after');
    want('the mark under the chosen tab', px(mark.height), 2);
    same('the colour of the mark under the chosen tab', mark.backgroundColor, token('--primary'));
    same('the colour of the word of the chosen tab', cs(on).color, token('--gray-9'));
    const off = row.querySelector('[data-testid=g-tab-archive]');
    if (!off.disabled) out.push('the Archive tab is not disabled');
    const seen = ratio(cs(off).color, token('--surface')) * (px(cs(off).opacity) === 1 ? 1 : 0);
    if (seen < 4.5) out.push(`the disabled tab reads at ${seen.toFixed(2)}:1 (opacity ${cs(off).opacity}), under 4.5:1`);
    return words(list[0]);
  };
  const crumbs = (tab) => {
    const nav = q('[data-testid=g-breadcrumbs] [data-testid=breadcrumbs]'), items = [...nav.children];
    for (let i = 1; i < items.length; i++) want(`the gap before the breadcrumb part ${i}`, box(items[i]).left - box(items[i - 1]).right, 10);
    const mids = items.map((e) => words(e).top + words(e).height / 2);
    if (Math.max(...mids) - Math.min(...mids) > 1) out.push('the breadcrumbs and their separators are not on one line');
    same('the colour of a breadcrumb link', cs(nav.querySelector('a')).color, token('--primary-text'));
    same('the colour of a breadcrumb separator', cs(nav.querySelector('.sep')).color, token('--gray-7'));
    want('the text of the breadcrumbs', px(cs(nav.querySelector('a')).fontSize), 14);
    // Beside the tabs in one row of the gallery, the words of the breadcrumbs sit on the line of the words of the tabs.
    const demoTop = (e) => Math.round(box(e.closest('.demo')).top);
    if (demoTop(nav) === demoTop(q('[data-testid=g-tabs]')) && !near(mids[0], tab.top + tab.height / 2, 1)) {
      out.push(`the words of the breadcrumbs are ${Math.round(tab.top + tab.height / 2 - mids[0])} px off the line of the words of the tabs`);
    }
  };
  // Several long links give way as a group: the row stays inside its demo, a cut part ends in an ellipsis and keeps a few letters.
  const many = () => {
    const nav = q('[data-testid=g-breadcrumbs-many] [data-testid=breadcrumbs]');
    if (!nav) return out.push('there is no breadcrumb with several long links');
    const parts = [...nav.querySelectorAll('a, .current')], end = box(nav.lastElementChild).right;
    if (end > box(nav).right + 1 || end > box(nav.closest('.card')).right + 1) out.push(`the breadcrumbs with several long links run ${Math.round(end - box(nav).right)} px past their row`);
    for (const e of parts) {
      // A flex box draws no ellipsis even with text-overflow set, so a cut part must not be one.
      if (e.scrollWidth > e.clientWidth + 1 && (cs(e).textOverflow !== 'ellipsis' || /flex|grid/.test(cs(e).display))) out.push(`the breadcrumb "${e.title}" is cut without an ellipsis`);
      if (box(e).width < 24) out.push(`the breadcrumb "${e.title}" is squeezed to ${Math.round(box(e).width)} px`);
    }
    // The links before the page's own part keep their ellipsis on a phone (issue #762): a long link is cut and draws one, and every part has one font size.
    const links = [...nav.querySelectorAll('a')];
    if (innerWidth <= 600 && !links.some(e => e.scrollWidth > e.clientWidth + 1 && cs(e).textOverflow === 'ellipsis')) out.push('no long link of the breadcrumb is cut with an ellipsis at a phone width');
    for (const e of parts) same(`the font size of the breadcrumb "${e.title}"`, px(cs(e).fontSize), 14);
    // One short link before a long title keeps its words: the title gives way, not the link.
    const one = q('[data-testid=g-breadcrumbs-long] a');
    if (one && one.scrollWidth > one.clientWidth + 1) out.push(`the link "${one.title}" before the long title is cut at ${innerWidth} px`);
  };
  // A part that is not cut is as wide as its words: no blank before the next separator, on any page (the last part has none after it).
  const snug = () => {
    for (const nav of document.querySelectorAll('[data-testid=breadcrumbs]')) {
      for (const e of nav.querySelectorAll('a:not(:last-child), .current:not(:last-child)')) {
        const blank = box(e).width - words(e).width;
        if (box(e).width > 0 && e.scrollWidth <= e.clientWidth + 1 && blank > 1) out.push(`the breadcrumb "${e.innerText}" has ${Math.round(blank)} px of blank after its words`);
      }
    }
  };
  // Every demo label of the gallery is one line, and the buttons of the demos in one row of a card start at one top.
  const rows = () => {
    for (const l of document.querySelectorAll('[data-testid=gallery-overlays] .demo-label, [data-testid=gallery-navigation] .demo-label')) {
      if (box(l).height > px(cs(l).lineHeight) * 1.5) out.push(`the label "${l.innerText}" takes more than one line`);
    }
    const tops = {};
    for (const b of document.querySelectorAll('[data-testid=gallery-overlays] .demo button.btn')) (tops[Math.round(box(b.closest('.demo')).top)] ??= []).push(Math.round(box(b).top));
    for (const list of Object.values(tops)) if (Math.max(...list) - Math.min(...list) > 1) out.push(`the buttons of one row of the overlays start at ${list.join(', ')} px`);
  };
  const shell = () => {
    const head = q('[data-testid=app-header]');
    want('the header', box(head).height, 60);
    same('the line under the header', `${cs(head).borderBottomWidth} ${cs(head).borderBottomColor}`, `1px ${token('--gray-3')}`);
    const nav = q('.navbar');
    if (nav && box(nav).width > 0) {
      same('the line beside the sidebar', `${cs(nav).borderInlineEndWidth} ${cs(nav).borderInlineEndColor}`, `1px ${token('--gray-3')}`);
      for (const l of nav.querySelectorAll('.nav-link')) if (box(l).width > 0) want(`the text of the sidebar link ${l.innerText.trim()}`, px(cs(l).fontSize), 14);
    }
  };
  const hovered = (sel) => [...document.querySelectorAll(sel)].find((e) => e.matches(':hover'));
  const parts = {
    static() { crumbs(tabs()); many(); snug(); rows(); shell(); return out; },
    'hover-tab'() {
      const t = hovered('[data-testid=g-tabs] .tab-btn');
      if (!t) return ['no tab is under the pointer'];
      if (matchMedia('(hover: hover)').matches) {
        same('the background of a tab under the pointer', cs(t).backgroundColor, bg('--gray-0'));
        same('the mark of a tab under the pointer', cs(t, '::after').backgroundColor, bg('--gray-3'));
        return out;
      }
      // A browser that reports a touch screen: the tint must not stick to a tapped tab, and the rule for a pointer is still there.
      same('the background of a tapped tab on a touch screen', cs(t).backgroundColor, 'rgba(0, 0, 0, 0)');
      const rules = [...document.styleSheets].flatMap((sh) => { try { return [...sh.cssRules]; } catch { return []; } })
        .filter((r) => r.conditionText === '(hover: hover)').flatMap((r) => [...r.cssRules]).map((r) => r.cssText);
      if (!rules.some((r) => r.includes('.tab-btn:hover:not(:disabled)') && r.includes('var(--gray-0)'))) out.push('no rule gives a tab under the pointer the light background');
      if (!rules.some((r) => r.includes('::after') && r.includes('.tab-btn:hover') && r.includes('var(--gray-3)'))) out.push('no rule gives a tab under the pointer the grey mark');
      return out;
    },
    'hover-crumb'() {
      const a = hovered('[data-testid=g-breadcrumbs] a');
      if (!a) return ['no breadcrumb link is under the pointer'];
      same('the underline of a breadcrumb link under the pointer', cs(a).textDecorationColor, cs(a).color);
      if (!cs(a).textDecorationLine.includes('underline')) out.push('a breadcrumb link under the pointer is not underlined');
      return out;
    },
    'hover-nav'() {
      snug();
      const l = hovered('.navbar .nav-link');
      if (!l || l.classList.contains('active')) return ['no link of the sidebar that is not chosen is under the pointer'];
      same('the background of a sidebar link under the pointer', cs(l).backgroundColor, bg('--gray-0'));
      return out;
    },
    'hover-nav-active'() {
      const l = hovered('.navbar .nav-link.active');
      if (!l) return ['the chosen link of the sidebar is not under the pointer'];
      same('the background of the chosen sidebar link under the pointer', cs(l).backgroundColor, bg('--primary-light-hover'));
      return out;
    },
    phone() {
      const small = (what, list) => { for (const e of list) if (box(e).height < 43.5 && box(e).width > 0) out.push(`${what} "${e.innerText.trim()}" is ${Math.round(box(e).height)} px high, under 44`); };
      small('the tab', document.querySelectorAll('[data-testid=g-tabs] .tab-btn'));
      small('the breadcrumb', document.querySelectorAll('[data-testid=g-breadcrumbs] a, [data-testid=g-breadcrumbs-long] a, [data-testid=g-breadcrumbs-many] a'));
      tabs();
      many();
      // Every part of every breadcrumb, the separators too, has its first line on one centre line (issue #762).
      for (const nav of document.querySelectorAll('[data-testid=breadcrumbs]')) {
        const mids = [...nav.children].filter(e => e.textContent.trim() && box(e).width > 0).map(e => { const r = document.createRange(); r.selectNodeContents(e); const f = r.getClientRects()[0]; return f.top + f.height / 2; });
        if (mids.length && Math.max(...mids) - Math.min(...mids) > 2) out.push(`the parts of the breadcrumb "${nav.innerText.replace(/\n/g, ' ')}" are not on one line (centres ${mids.map(Math.round).join(', ')})`);
      }
      if (document.documentElement.scrollWidth > innerWidth + 1) out.push(`the page is ${document.documentElement.scrollWidth} px wide in a window of ${innerWidth}`);
      const long = q('[data-testid=g-breadcrumbs-long] .current');
      if (!long) out.push('there is no breadcrumb with a long title');
      else {
        if (box(long).right > box(long.closest('.card')).right) out.push('the long breadcrumb runs past its card');
        if (long.scrollWidth > long.clientWidth + 1 || long.scrollHeight > long.clientHeight + 1) out.push('the long breadcrumb is cut: its title wraps whole on a phone (issue #762)');
        if (box(long).height < 20 * 1.5) out.push('the long breadcrumb does not wrap onto a second line');
        if (long.title !== long.textContent) out.push('the long breadcrumb has no title with its whole text');
        const link = long.parentElement.querySelector('a');
        if (link.scrollWidth > link.clientWidth + 1) out.push('the link before the long breadcrumb is cut, not the title');
      }
      const name = q('[data-testid=app-header] .brand-name');
      if (!name || box(name).width === 0) out.push('the header shows no product name beside the logo');
      const avatar = q('[data-testid=app-header] .header-account .avatar'), button = q('[data-testid=app-header] .header-user .btn');
      if (avatar && button) {
        // The review of #544: the avatar is as high as the buttons (issue #406) but round and tinted, so it reads as the person and not
        // as one more icon button; it keeps a 1 px ring.
        same('the height of the avatar in the header', Math.round(box(avatar).height), Math.round(box(button).height));
        if (parseFloat(cs(avatar).borderTopLeftRadius) < box(avatar).height / 2 - 1) out.push(`the avatar in the header is not round (corner ${cs(avatar).borderTopLeftRadius})`);
        if (cs(avatar).backgroundColor === cs(button).backgroundColor) out.push('the avatar in the header has the background of the buttons, not its tint');
        if (parseFloat(cs(avatar).borderTopWidth) < 1) out.push('the avatar in the header has no ring');
      }
      return out;
    },
  };
  return parts[part]();
}
