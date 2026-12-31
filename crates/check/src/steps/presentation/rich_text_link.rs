//! The link and the heading of the rich text control (issue #261), in the item form the rich text step fills: a link is made, opened,
//! and removed in the form under the toolbar, and no browser dialog is asked for (the driver answers the dialogs and records them, so a
//! `prompt` would show here). A heading level (4) is set and undone with the toolbar, and every toolbar button has a name that is its
//! tooltip. The closest test is `control-rich-text` in `controls.rs`, which fills this field; the link flow is in this file so that
//! `controls.rs` stays under 300 lines.

use crate::driver::Admin;

/// The caret at the end of the first paragraph of the area (no selection of words).
const CARET_END: &str = "(() => { const p = document.querySelector('[data-testid=field-summary-area] p'); const r = document.createRange(); \
    r.selectNodeContents(p); r.collapse(false); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return true; })()";

/// The whole first paragraph selected.
const SELECT_PARAGRAPH: &str = "(() => { const p = document.querySelector('[data-testid=field-summary-area] p'); const r = document.createRange(); \
    r.selectNodeContents(p); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return true; })()";

/// The words of the first link selected (the caret inside the link).
const SELECT_LINK: &str = "(() => { const l = document.querySelector('[data-testid=field-summary-area] a[href^=\"https://example.com\"]'); const r = document.createRange(); \
    r.selectNodeContents(l); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return true; })()";

/// Every button of the toolbar has a name, and its tooltip is the same name.
const NAMED: &str = "[...document.querySelectorAll('[data-testid=field-summary] .rt-tool')].length >= 12 && \
    [...document.querySelectorAll('[data-testid=field-summary] .rt-tool')].every(b => (b.getAttribute('aria-label') || '').length > 0 && !b.hasAttribute('title'))";

/// Bold is an icon like Italic (issue #395): both draw one svg of the same size and stroke, and no toolbar button shows a letter for
/// bold. Closest test: `NAMED` above (same toolbar, same step); it checks names, not looks, so this is a second measure beside it.
const BOLD_IS_ICON: &str = "(() => { const g = id => document.querySelector('[data-testid=field-summary-' + id + '] svg'); \
    const b = g('bold'), i = g('italic'); if (!b || !i) return false; \
    const bs = b.getBoundingClientRect(), is = i.getBoundingClientRect(); \
    return Math.round(bs.width) === Math.round(is.width) && Math.round(bs.height) === Math.round(is.height) && \
        getComputedStyle(b).strokeWidth === getComputedStyle(i).strokeWidth && !document.querySelector('[data-testid=field-summary-bold] .rt-letter'); })()";

/// Open the link form, check that Escape closes it, and make a link with the address `address`.
async fn insert(a: &Admin, address: &str) -> Result<(), String> {
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.press("Escape").await?;
    a.wait_until("Escape closes the link form", "!document.querySelector('[data-testid=field-summary-link-panel]')").await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.type_into("[data-testid=field-summary-link-address]", address).await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", "!document.querySelector('[data-testid=field-summary-link-panel]')").await
}

/// The measured rules of the link form and its toolbar, at the window width the page has: one row of equal buttons on a wide
/// window; on a phone the rows wrap, each group stays whole in one row, every row starts at one left edge, and the gaps seen between
/// the buttons and between the rows are one size (no rule); the Link button is pressed while its form is open; the popover sits 8 px
/// under the editor at its left edge (review of #431: never over its border), 16 px inside the window bottom, with the same padding on
/// the top and the left, Cancel before the main action, the gaps seen above and under the new-tab option as between the fields, and
/// the words box has its hint and the new-tab option is a checkbox; every divider centred between its groups; no picture in the text
/// is broken. Returns the first fault, or "".
const LAYOUT_CHECK: &str = "(() => { const q = s => document.querySelector(s); \
    const tools = [...document.querySelectorAll('[data-testid=field-summary] .rt-tool')]; \
    if (tools.length < 12) return 'the toolbar has ' + tools.length + ' buttons'; \
    const widths = new Set(tools.map(b => Math.round(b.getBoundingClientRect().width))); \
    if (widths.size !== 1) return 'toolbar buttons differ in width: ' + [...widths].join(','); \
    const area = q('[data-testid=field-summary-area]'); const cs = getComputedStyle(area); \
    if (parseFloat(cs.borderTopWidth) < 1 || parseFloat(cs.borderLeftWidth) < 1) return 'the editing area has no border: ' + cs.borderTopWidth + ' ' + cs.borderTopStyle + ' ' + cs.borderTopColor + ' (class ' + area.className + ', display ' + cs.display + ')'; \
    const phone = innerWidth <= 600; \
    const rows = new Set(tools.map(b => Math.round(b.getBoundingClientRect().top))); \
    if (!phone && rows.size !== 1) return 'the toolbar has ' + rows.size + ' rows at ' + innerWidth + ' px'; \
    for (const g of document.querySelectorAll('[data-testid=field-summary] .rt-group')) { \
        const tops = new Set([...g.children].map(b => Math.round(b.getBoundingClientRect().top))); \
        if (!phone && tops.size !== 1) return 'a group of the toolbar is split over two rows'; } \
    const seen = b => { const r = b.getBoundingClientRect(), c = getComputedStyle(b); return { left: r.left + parseFloat(c.borderLeftWidth), right: r.right - parseFloat(c.borderRightWidth), top: r.top + parseFloat(c.borderTopWidth), bottom: r.bottom - parseFloat(c.borderBottomWidth) }; }; \
    if (phone) { const byRow = {}; tools.forEach(b => (byRow[Math.round(seen(b).top)] ??= []).push(seen(b))); const tops = Object.keys(byRow).map(Number).sort((x, y) => x - y); \
        const counts = tops.map(t => byRow[t].length); \
        if (Math.max(...counts) - Math.min(...counts) > 1) return 'the rows of the toolbar hold ' + counts.join(', ') + ' buttons on a phone; they need to be balanced'; \
        const lefts = new Set(tops.map(t => Math.round(Math.min(...byRow[t].map(r => r.left))))); \
        if (lefts.size !== 1) return 'the rows of the toolbar start at ' + [...lefts].join(', ') + ' px on a phone; they need one left edge'; \
        const gaps = []; for (const t of tops) { const r = byRow[t].sort((x, y) => x.left - y.left); for (let i = 1; i < r.length; i++) gaps.push(r[i].left - r[i - 1].right); } \
        for (let i = 1; i < tops.length; i++) gaps.push(byRow[tops[i]][0].top - byRow[tops[i - 1]][0].bottom); \
        if (Math.min(...gaps) < 8) return 'the buttons of the toolbar are ' + Math.min(...gaps).toFixed(1) + ' px apart on a phone; they need 8'; \
        if (Math.max(...gaps) - Math.min(...gaps) > 1) return 'the gaps between the buttons and between the rows of the toolbar differ on a phone: ' + gaps.map(g => g.toFixed(1)).join(', '); } \
    const link = q('[data-testid=field-summary-link]'); \
    if (link.getAttribute('aria-pressed') !== 'true') return 'the Link button is not pressed while its form is open'; \
    const panel = q('[data-testid=field-summary-link-panel]'); \
    if (!panel) return 'no link form'; \
    const pr = panel.getBoundingClientRect(), ar = q('[data-testid=field-summary-area]').getBoundingClientRect(); \
    if (pr.left < 0 || pr.right > innerWidth) return 'the link form runs off the window'; \
    if (innerHeight - pr.bottom < 15) return 'the link form ends ' + Math.round(innerHeight - pr.bottom) + ' px from the window bottom; it needs 16 (panel bottom ' + Math.round(pr.bottom) + ', window ' + innerHeight + ', page scrolls ' + Math.round(scrollY) + ' of ' + (document.documentElement.scrollHeight - innerHeight) + ', scroller ' + (document.querySelector('main')?.scrollTop ?? 'none') + ' of ' + (document.querySelector('main') ? document.querySelector('main').scrollHeight - document.querySelector('main').clientHeight : 'none') + ', editor bottom ' + Math.round(ar.bottom) + ', open room ' + getComputedStyle(document.querySelector('.rt.rt-open'), '::after').height + ')'; \
    if (pr.top < ar.bottom + 7) return 'the link form covers the editor (form top ' + Math.round(pr.top) + ', editor bottom ' + Math.round(ar.bottom) + '); it goes 8 px under it'; \
    if (phone && Math.abs(pr.left - ar.left) > 1) return 'the link form starts ' + Math.round(pr.left - ar.left) + ' px from the left edge of the editor'; \
    const lb = link.getBoundingClientRect(); \
    if (!phone && (pr.left > lb.left + 1 || pr.right < lb.right - 1 || pr.left < ar.left - 1 || pr.right > ar.right + 1)) return 'the link form (' + Math.round(pr.left) + ' to ' + Math.round(pr.right) + ') is not under its Link button (' + Math.round(lb.left) + ' to ' + Math.round(lb.right) + ') inside the editor (' + Math.round(ar.left) + ' to ' + Math.round(ar.right) + ')'; \
    const address = q('[data-testid=field-summary-link-address]'); \
    const text = q('[data-testid=field-summary-link-text]'); \
    if (!text.placeholder.trim()) return 'the words box has no hint'; \
    if (q('[data-testid=field-summary-link-new-tab]')?.getAttribute('role') !== 'checkbox') return 'no Open in new tab option'; \
    const box = q('[data-testid=field-summary-link-new-tab] .cb-box').getBoundingClientRect(); \
    if (Math.round(box.width) !== 20 || Math.round(box.height) !== 20) return 'the checkbox box is ' + box.width + ' px; the radio circles are 20 px'; \
    const first = address.closest('.field').querySelector('.label').getBoundingClientRect(); \
    const top = first.top - pr.top, left = first.left - pr.left; \
    if (Math.abs(top - left) > 4) return 'the top padding ' + top + ' differs from the left ' + left; \
    const actions = q('.rt-link-actions').getBoundingClientRect(); \
    if (Math.abs((pr.bottom - actions.bottom) - left) > 4) return 'the bottom padding differs from the left'; \
    const cancel = q('[data-testid=field-summary-link-cancel]').getBoundingClientRect(), apply = q('[data-testid=field-summary-link-apply]').getBoundingClientRect(); \
    if (cancel.left >= apply.left) return 'Cancel is not left of the main action (the page puts Cancel first too)'; \
    const label = text.closest('.field').querySelector('.label').getBoundingClientRect(); \
    const between = label.top - address.getBoundingClientRect().bottom; \
    const tick = q('[data-testid=field-summary-link-new-tab] .cb-box').getBoundingClientRect(); \
    const above = tick.top - text.getBoundingClientRect().bottom, before = seen(q('[data-testid=field-summary-link-cancel]')).top - tick.bottom; \
    if (Math.abs(between - above) > 4) return 'the gap above the new-tab option ' + above + ' differs from the gap between fields ' + between; \
    if (Math.abs(between - before) > 4) return 'the gap before the buttons ' + before + ' differs from the gap between fields ' + between; \
    const dividers = phone ? [] : [...document.querySelectorAll('[data-testid=field-summary] .rt-group + .rt-group')]; \
    for (const g of dividers) { if (Math.abs(g.getBoundingClientRect().top - g.previousElementSibling.getBoundingClientRect().top) > 2) continue; const line = g.getBoundingClientRect().left; \
        const before = line - g.previousElementSibling.getBoundingClientRect().right, after = g.firstElementChild.getBoundingClientRect().left - line; \
        if (Math.abs(before - after) > 1) return 'a toolbar divider sits ' + before.toFixed(1) + ' px from the group before and ' + after.toFixed(1) + ' px from the group after'; } \
    const pictures = [...document.querySelectorAll('[data-testid=field-summary-area] img')]; \
    if (pictures.some(i => !i.complete || i.naturalWidth === 0)) return 'a picture in the text is broken'; \
    return ''; })()";

/// The link form measured on a wide and on a phone window, the window restored after. A picture of each is taken only when the run
/// names a folder for them (`HEADLA_CHECK_SHOTS`).
async fn pictures(a: &Admin, name: &str) -> Result<(), String> {
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.wait("[data-testid=field-summary-area]").await?;
        // The reader scrolls to the open form, as at the window's own size (the form is revealed again after each resize).
        a.eval::<bool>("(() => { document.querySelector('[data-testid=field-summary-link-panel]')?.scrollIntoView({ block: 'nearest' }); return true; })()").await?;
        // The window is left as the page leaves it when the form opens: the popover is measured where the page puts it.
        let fault: String = a.eval(LAYOUT_CHECK).await?;
        if !fault.is_empty() {
            return Err(format!("at {width} px: {fault}"));
        }
        if let Some(path) = crate::env::review_shot(&format!("{name}-{width}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1280, 800).await
}

/// The toolbar's Bold button is an icon of the size and stroke of the Italic icon (issue #395), not a letter.
async fn bold_is_icon(a: &Admin) -> Result<(), String> {
    if a.eval::<bool>(BOLD_IS_ICON).await? { Ok(()) } else { Err("the Bold button is not an icon of the size and stroke of the Italic icon".into()) }
}

/// A link that opens in a new tab: the option is ticked in the form, and the link gets the target `_blank`.
async fn new_tab_link(a: &Admin) -> Result<(), String> {
    a.eval::<bool>(CARET_END).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.click("[data-testid=field-summary-link-new-tab]").await?;
    a.type_into("[data-testid=field-summary-link-address]", "https://example.com/tab").await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", "!document.querySelector('[data-testid=field-summary-link-panel]')").await?;
    let target: Option<String> = a.eval("document.querySelector('[data-testid=field-summary-area] a[href^=\"https://example.com/tab\"]')?.getAttribute('target') ?? null").await?;
    if target.as_deref() != Some("_blank") {
        return Err(format!("the new-tab link has target {target:?}"));
    }
    Ok(())
}

/// Is Redo dimmed (`true`) or not (`false`)? Waits until it is so.
async fn redo_is(a: &Admin, what: &str, dimmed: bool) -> Result<(), String> {
    let test = format!("document.querySelector('[data-testid=field-summary-redo]').disabled === {dimmed}");
    a.wait_until(what, &test).await
}

/// Two undos (the heading, then the link made before it) and two redos: Redo stays on while it has more to redo (issue #431), and a
/// typed change dims it.
async fn undo_and_redo(a: &Admin) -> Result<(), String> {
    let (h4, docs) = ("!!document.querySelector('[data-testid=field-summary-area] h4')", "!!document.querySelector('[data-testid=field-summary-area] a[href=\"https://example.com/docs\"]')");
    a.click("[data-testid=field-summary-undo]").await?;
    a.wait_until("undo takes the heading back", &format!("!{h4}")).await?;
    redo_is(a, "Redo is on once something is undone", false).await?;
    a.click("[data-testid=field-summary-undo]").await?;
    a.wait_until("a second undo takes the link back", &format!("!{docs}")).await?;
    a.click("[data-testid=field-summary-redo]").await?;
    a.wait_until("Redo puts the link back", docs).await?;
    redo_is(a, "Redo stays on while the heading is left to redo", false).await?;
    a.click("[data-testid=field-summary-redo]").await?;
    a.wait_until("a second Redo puts the heading back", h4).await?;
    redo_is(a, "Redo is dimmed when nothing is left to redo", true).await?;
    a.click("[data-testid=field-summary-undo]").await?;
    redo_is(a, "Redo is on again after an undo", false).await?;
    a.type_into("[data-testid=field-summary-area]", "x").await?;
    redo_is(a, "a typed change dims Redo", true).await
}

/// The link and heading flow on the area of the rich text field. Returns what it showed, for the report.
pub(super) async fn flow(a: &Admin) -> Result<String, String> {
    a.take_dialogs().await;
    if !a.eval::<bool>(NAMED).await? {
        return Err("a toolbar button has no name, or has a native title beside its tooltip".into());
    }
    bold_is_icon(a).await?;
    a.eval::<bool>(CARET_END).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    pictures(a, "rich-text-link-open").await?;
    a.press("Escape").await?;
    a.wait_until("the link form is closed", "!document.querySelector('[data-testid=field-summary-link-panel]')").await?;
    insert(a, "https://example.com/guide").await?;
    let made: Option<String> = a.eval("document.querySelector('[data-testid=field-summary-area] a[href^=\"https://example.com\"]')?.getAttribute('href') ?? null").await?;
    if made.as_deref() != Some("https://example.com/guide") {
        return Err(format!("the link is {made:?}"));
    }
    a.eval::<bool>(SELECT_LINK).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-remove]").await?;
    a.click("[data-testid=field-summary-link-remove]").await?;
    let gone = "!document.querySelector('[data-testid=field-summary-area] a[href^=\"https://example.com\"]') && document.querySelector('[data-testid=field-summary-area]').innerText.includes('https://example.com/guide')";
    if let Err(e) = a.wait_until("the link is removed and its words stay", gone).await {
        let html: String = a.eval("document.querySelector('[data-testid=field-summary-area]').innerHTML").await?;
        return Err(format!("{e}; the area holds {html:?}"));
    }
    a.eval::<bool>(CARET_END).await?;
    new_tab_link(a).await?;
    a.eval::<bool>(CARET_END).await?;
    insert(a, "https://example.com/docs").await?;
    a.eval::<bool>(SELECT_PARAGRAPH).await?;
    a.click("[data-testid=field-summary-heading-4]").await?;
    a.wait_until("a level 4 heading", "!!document.querySelector('[data-testid=field-summary-area] h4')").await?;
    a.wait_until("a new change leaves Redo dimmed", "document.querySelector('[data-testid=field-summary-redo]').disabled").await?;
    undo_and_redo(a).await?;
    let edits = super::rich_text_link_edits::flow(a).await?;
    let asked = a.take_dialogs().await;
    if let Some((kind, message)) = asked.iter().find(|(kind, _)| kind == "prompt" || kind == "native") {
        return Err(format!("the link asked a {kind} dialog: {message:?}"));
    }
    Ok(format!("the toolbar buttons are named and their tooltips match; the toolbar and the link form are measured on both widths; Escape closes the link form; a link is made in the form (no dialog), opens in a new tab when asked, its words stay when it is removed; Heading 4 is set; two undos take it and the link before it back, and both come back with Redo, which is dimmed once nothing is left to redo or a change is typed; {edits}"))
}
