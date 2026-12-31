//! The `control-markdown` step (registered in `controls.rs`): Markdown is drawn as elements, a script in it is only text, and the
//! Write and Preview tabs show one pane at a time (issue #267): by a click, by Ctrl+Alt+P (⌘⌥P on a Mac, also on a layout whose P key types another letter; Ctrl+Shift+P is left to the browser) with the change announced and the focus
//! on the pane now shown, and both panes only when "Side by side" is turned on in the field's menu (a switch that says On or Off;
//! the shortcut is the tooltip of the tabs). The tab row is measured too.

use super::controls::fill;
use crate::driver::Admin;
use serde_json::Value;

/// Which panes are on the page, as "text|preview" with `true` for one a person sees.
const PANES: &str = "(() => { const s = e => !!e && e.checkVisibility(); return [s(document.querySelector('[data-testid=field-body]')), s(document.getElementById('field-body-tab-panel-preview'))].join('|'); })()";

/// Press a key chord on whatever has the focus: `key` is the letter the layout types, `code` the physical key.
fn press(key: &str, code: &str, modifier: &str, shift: bool, alt: bool) -> String {
    format!("(() => {{ const el = document.activeElement || document.body; el.dispatchEvent(new KeyboardEvent('keydown', {{ key: '{key}', code: '{code}', {modifier}: true, shiftKey: {shift}, altKey: {alt}, bubbles: true, cancelable: true }})); return true; }})()")
}

/// Ctrl+Alt+P (`ctrl`) or ⌘⌥P (Option+P types a symbol on a Mac, so `key` is not a P; `code` is KeyP either way).
fn shortcut(ctrl: bool) -> String {
    if ctrl { press("p", "KeyP", "ctrlKey", false, true) } else { press("π", "KeyP", "metaKey", false, true) }
}

/// Wait until the panes are `want` ("true|false": the text alone).
async fn panes(a: &Admin, what: &str, want: &str) -> Result<(), String> {
    let js = format!("{PANES} === '{want}'");
    if a.wait_until(what, &js).await.is_ok() {
        return Ok(());
    }
    let now: String = a.eval(PANES).await?;
    Err(format!("{what}: the panes (text|preview) are {now}, wanted {want}"))
}

/// The preview draws marks as elements; a script and a javascript: link are only text.
async fn drawn(a: &Admin) -> Result<(), String> {
    a.wait_until(
        "the preview",
        "document.querySelector('[data-testid=field-body-preview] h2')?.innerText === 'Self-test'",
    )
    .await?;
    let shown: Value = a
        .eval("(() => { const p = document.querySelector('[data-testid=field-body-preview]'); return {strong: p.querySelector('strong')?.innerText, em: p.querySelector('em')?.innerText, scripts: p.querySelectorAll('script').length, text: p.innerText, js: [...p.querySelectorAll('a')].filter(x => x.href.startsWith('javascript')).length, good: p.querySelector('a[href=\"https://example.com\"]') !== null, ran: window.__md === undefined}; })()")
        .await?;
    if shown["strong"] != "bold"
        || shown["em"] != "slanted"
        || shown["scripts"] != 0
        || shown["js"] != 0
        || shown["good"] != true
        || shown["ran"] != true
    {
        return Err(format!("the preview is not right: {shown}"));
    }
    if !shown["text"].as_str().unwrap_or("").contains("<script>") {
        return Err("the script was not shown as text".into());
    }
    Ok(())
}

/// The tab row sits on the label line (issue #365): both tabs as tall as each other, the label and the tabs side by side (their
/// middles within 2 px, the tabs to the right of the label), the text area under both and the hint close under it, as on every field of
/// the item form (issue #95), the row ending at the right edge of the text area, and the menu button an icon button as tall as a tab with
/// a name (its tooltip).
async fn lined_up(a: &Admin) -> Result<(), String> {
    let m: Vec<f64> = a
        .eval("(() => { const r = s => document.querySelector(s).getBoundingClientRect(); const w = r('[data-testid=field-body-tab-write]'), p = r('[data-testid=field-body-tab-preview]'), l = r('#field-body-label'), b = r('[data-testid=field-body-bar]'), e = r('.md-editor'), d = r('.md-field .description'), m = document.querySelector('[data-testid=field-body-view-menu]'); return [w.height, p.height, (l.top + l.bottom) / 2 - (b.top + b.bottom) / 2, b.left - l.right, b.right - e.right, e.top - Math.max(l.bottom, b.bottom), m.getBoundingClientRect().height - w.height, (m.getAttribute('aria-label') || '').length, d.top - e.bottom]; })()")
        .await?;
    match m[..] {
        [w, p, mid, gap, edge, below, menu, name, hint] if (0.0..=8.0).contains(&hint) && (w - p).abs() < 0.5 && mid.abs() <= 2.0 && gap >= 0.0 && edge.abs() < 1.0 && below >= -0.5 && menu.abs() < 0.5 && name > 0.0 => Ok(()),
        _ => Err(format!("the tab row is not on the label line, the hint is not close under the text area or the menu button is not a tab's height with a name (write height, preview height, label middle minus row middle, row left minus label right, row right minus field right, text area top minus label line bottom, menu height minus tab height, name length, hint top minus text area bottom): {m:?}")),
    }
}

/// The mark of an edited field ("Changed") lies clear of the tabs and the menu button on the label line.
async fn changed_mark(a: &Admin) -> Result<(), String> {
    const MARK: &str = "document.querySelector('.field-changed:has([data-testid=field-body]) > .field-changed-note')";
    a.wait_until("the Changed mark of the edited Body field", &format!("{MARK} !== null")).await?;
    let clear: bool = a
        .eval(&format!("(() => {{ const n = {MARK}.getBoundingClientRect(), b = document.querySelector('[data-testid=field-body-bar]').getBoundingClientRect(); return n.right <= b.left + 0.5 || n.left >= b.right - 0.5 || n.bottom <= b.top + 0.5 || n.top >= b.bottom - 0.5; }})()"))
        .await?;
    if clear { Ok(()) } else { Err("the Changed mark of the Body field lies over its tabs or menu button".into()) }
}

/// The shortcut switches tab, says so, and puts the focus on the pane now shown.
async fn by_shortcut(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(() => { document.querySelector('[data-testid=field-body]').focus(); return true; })()").await?;
    // Ctrl+Shift+P belongs to the browser (a private window in Firefox): the field leaves it alone.
    a.eval::<bool>(&press("P", "KeyP", "ctrlKey", true, false)).await?;
    panes(a, "Ctrl+Shift+P to leave the text alone", "true|false").await?;
    // An Arabic layout: the P key types ح, but the physical key is still KeyP.
    a.eval::<bool>(&press("ح", "KeyP", "ctrlKey", false, true)).await?;
    panes(a, "Ctrl+Alt+P on an Arabic layout to show the preview alone", "false|true").await?;
    a.eval::<bool>(&shortcut(true)).await?;
    panes(a, "Ctrl+Alt+P to show the text alone", "true|false").await?;
    a.eval::<bool>(&shortcut(true)).await?;
    panes(a, "Ctrl+Alt+P to show the preview alone", "false|true").await?;
    a.wait_until(
        "the preview to be announced and focused",
        "document.querySelector('[data-testid=field-body-said]').innerText === 'Showing the preview' && document.activeElement?.id === 'field-body-tab-panel-preview'",
    )
    .await?;
    a.eval::<bool>(&shortcut(false)).await?;
    panes(a, "⌘⌥P to show the text alone", "true|false").await?;
    a.wait_until(
        "the text to be announced and focused",
        "document.querySelector('[data-testid=field-body-said]').innerText === 'Showing the text to write' && document.activeElement?.dataset?.testid === 'field-body'",
    )
    .await
}

/// The menu: "Side by side" is a row with a switch and the words On or Off; the shortcut is not in the menu (it is the tabs' tooltip).
async fn menu_look(a: &Admin) -> Result<(), String> {
    let m: Value = a
        .eval("(() => { const q = s => document.querySelector(s), row = q('[data-testid=field-body-side-by-side]'), sw = q('[data-testid=field-body-side-by-side-switch]'), state = q('[data-testid=field-body-side-by-side-state]'); return {checked: row?.getAttribute('aria-checked'), switch: !!sw && sw.checkVisibility() && sw.getBoundingClientRect().width >= 30, inside: !!sw && row.contains(sw), state: state?.innerText || '', shortcut: !!q('[data-testid=field-body-shortcut]') || (row?.parentElement?.innerText || '').includes('Ctrl+Shift+P') || (row?.parentElement?.innerText || '').includes('⌘⇧P') }; })()")
        .await?;
    if m["checked"] != "false" || m["switch"] != true || m["inside"] != true || m["state"] != "Off" || m["shortcut"] != false {
        return Err(format!("the Side by side row is not a switch that says Off, or the shortcut is still in the menu: {m}"));
    }
    Ok(())
}

/// Side by side keeps a labelled row as tall as the row of tabs: a heading over each pane (the form's label style) and the menu at
/// the end, so the way back is always on the page. The headings start at the edges of their panes.
async fn split_bar(a: &Admin, tabs_height: f64) -> Result<(), String> {
    let m: Vec<f64> = a
        .eval("(() => { const q = s => document.querySelector(s), r = s => q(s).getBoundingClientRect(), b = r('[data-testid=field-body-bar]'), w = r('[data-testid=field-body-title-write]'), p = r('[data-testid=field-body-title-preview]'), t = r('[data-testid=field-body]'), v = r('#field-body-tab-panel-preview'), m = r('[data-testid=field-body-view-menu]'); return [b.height, w.left - t.left, p.left - v.left, m.right - v.right, q('[data-testid=field-body-tabs]') ? 1 : 0]; })()")
        .await?;
    match m[..] {
        [h, w, p, menu, 0.0] if (h - tabs_height).abs() < 0.5 && w.abs() < 0.5 && p.abs() < 0.5 && menu.abs() < 0.5 => Ok(()),
        _ => Err(format!("side by side, the row (height, Write heading from its pane, Preview heading from its pane, menu from the pane's right edge, tabs shown) is {m:?}, the row of tabs {tabs_height:.1}px")),
    }
}

/// The height of the row above the panes.
async fn bar_height(a: &Admin) -> Result<f64, String> {
    a.eval("document.querySelector('[data-testid=field-body-bar]').getBoundingClientRect().height").await
}

/// Side by side is off at first, turned on from the field's menu, and off again from the same menu.
async fn side_by_side(a: &Admin) -> Result<(), String> {
    let tabs_height = bar_height(a).await?;
    for (on, want) in [(true, "true|true"), (false, "true|false"), (true, "true|true"), (false, "true|false")] {
        a.click("[data-testid=field-body-view-menu]").await?;
        a.wait("[data-testid=field-body-side-by-side]").await?;
        if on {
            menu_look(a).await?;
        }
        a.click("[data-testid=field-body-side-by-side]").await?;
        panes(a, if on { "side by side" } else { "side by side turned off" }, want).await?;
        let tabs = a.count("[data-testid=field-body-tabs]").await;
        if tabs != usize::from(!on) {
            return Err(format!("side by side {on}: {tabs} rows of tabs"));
        }
        if on {
            a.wait_until(
                "the two panes side by side to be as tall as each other",
                "Math.abs(document.querySelector('[data-testid=field-body]').getBoundingClientRect().height - document.getElementById('field-body-tab-panel-preview').getBoundingClientRect().height) < 1",
            )
            .await?;
            split_bar(a, tabs_height).await?;
        }
    }
    Ok(())
}

/// The field ends at one place on both tabs (the empty text area and the note of an empty preview are one height, nothing under
/// the text area), and the guide link of the hint is on one line.
async fn steady(a: &Admin) -> Result<(), String> {
    const FIELD: &str = "(() => { const f = document.querySelector('.md-field'), r = f.getBoundingClientRect(), g = document.querySelector('[data-testid=field-body-guide]'); return [r.height, g.getClientRects().length]; })()";
    let write: Vec<f64> = a.eval(FIELD).await?;
    a.click("[data-testid=field-body-tab-preview]").await?;
    panes(a, "the Preview tab of an empty field", "false|true").await?;
    let preview: Vec<f64> = a.eval(FIELD).await?;
    a.click("[data-testid=field-body-tab-write]").await?;
    panes(a, "back to Write on an empty field", "true|false").await?;
    match (&write[..], &preview[..]) {
        ([w, 1.0], [p, 1.0]) if (w - p).abs() < 0.5 => Ok(()),
        _ => Err(format!("an empty field is not as tall on both tabs, or the guide link breaks (height, link lines): Write {write:?}, Preview {preview:?}")),
    }
}

/// The preview has the corners of the text area, and its first line starts at its padding (no extra top margin of a heading).
async fn preview_look(a: &Admin) -> Result<(), String> {
    let m: Vec<f64> = a
        .eval("(() => { const v = document.getElementById('field-body-tab-panel-preview'), t = document.querySelector('[data-testid=field-body]'), c = getComputedStyle(v), w = document.querySelector('[data-testid=field-body-preview]').firstElementChild, first = w.firstElementChild || w; return [parseFloat(c.borderTopLeftRadius), parseFloat(getComputedStyle(t).borderTopLeftRadius), first.getBoundingClientRect().top - v.getBoundingClientRect().top - parseFloat(c.borderTopWidth) - parseFloat(c.paddingTop)]; })()")
        .await?;
    match m[..] {
        [pr, tr, top] if (pr - tr).abs() < 0.5 && top.abs() < 0.5 => Ok(()),
        _ => Err(format!("the preview (corner radius, text area radius, first line below the padding) is {m:?}")),
    }
}

/// A field with text is as tall on Write as on Preview, so nothing below it moves when the tab changes.
async fn filled_height(a: &Admin) -> Result<(), String> {
    const FIELD: &str = "document.querySelector('.md-field').getBoundingClientRect().height";
    let write: f64 = a.eval(FIELD).await?;
    a.click("[data-testid=field-body-tab-preview]").await?;
    panes(a, "the Preview tab of a filled field", "false|true").await?;
    let preview: f64 = a.eval(FIELD).await?;
    a.click("[data-testid=field-body-tab-write]").await?;
    panes(a, "back to Write on a filled field", "true|false").await?;
    if (write - preview).abs() < 0.5 {
        Ok(())
    } else {
        Err(format!("a filled field is {write} px on Write and {preview} px on Preview: the fields below would jump"))
    }
}

/// Every `aria-controls` of the tabs names an element that is on the page, on the Write tab too (the preview pane stays in the
/// page, hidden), so no tab points at an id that does not exist.
async fn controls_exist(a: &Admin, what: &str) -> Result<(), String> {
    let missing: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=field-body-tabs] [aria-controls]')].map(e => e.getAttribute('aria-controls')).filter(id => !document.getElementById(id))")
        .await?;
    // The menu button's `aria-controls` names a popover that is drawn only while the menu is open (aria-expanded=false allows that): not counted.
    if missing.is_empty() { Ok(()) } else { Err(format!("{what}: aria-controls names ids that are not on the page: {missing:?}")) }
}

/// The window changes size while the field is on the page: the menu and the tabs follow with no reload (issue #437). Narrow, a field
/// that was side by side shows its tabs and the menu stays (its row off); wide again, the row works.
async fn resized(a: &Admin) -> Result<(), String> {
    const MENU: &str = "document.querySelector('[data-testid=field-body-view-menu]') !== null";
    a.resize(1440, 900).await?;
    a.wait_until("the menu on a wide window", MENU).await?;
    a.click("[data-testid=field-body-view-menu]").await?;
    a.click("[data-testid=field-body-side-by-side]").await?;
    panes(a, "side by side before the window shrinks", "true|true").await?;
    a.resize(390, 844).await?;
    a.wait_until("the tabs and the menu on a phone", &format!("{MENU} && document.querySelector('[data-testid=field-body-tabs]') !== null")).await?;
    controls_exist(a, "on a phone").await?;
    changed_mark(a).await?;
    // Side by side needs room: on a phone its row is there, off, and says why.
    a.click("[data-testid=field-body-view-menu]").await?;
    a.wait_until("the Side by side row to be off on a phone", "document.querySelector('[data-testid=field-body-side-by-side]')?.disabled === true").await?;
    a.eval::<bool>("(() => { document.querySelector('[data-testid=field-body-view-menu]').click(); return true; })()").await?;
    a.resize(1440, 900).await?;
    a.wait_until("the menu to come back on a wide window", MENU).await?;
    a.click("[data-testid=field-body-view-menu]").await?;
    a.click("[data-testid=field-body-side-by-side]").await?;
    panes(a, "side by side turned off again", "true|false").await?;
    a.clear_size().await
}

/// The pull-up of the "Changed" band (#1186) holds for the box of a Markdown field only: a box that holds a form with a Markdown field deeper
/// down (the dialog of a linked item's "Create new") stays where it is. The probe is a box of that kind placed beside the form's boxes.
async fn band_pull(a: &Admin) -> Result<(), String> {
    let m: Vec<f64> = a
        .eval("(() => { const h = document.querySelector('.item-fields'), body = document.querySelector('[data-testid=field-box-body]'), w = document.createElement('div'); w.innerHTML = '<div><div class=\"md-field\"></div></div>'; h.appendChild(w); const deep = parseFloat(getComputedStyle(w).marginTop); w.remove(); return [parseFloat(getComputedStyle(body).marginTop), deep]; })()")
        .await?;
    match m[..] {
        [own, deep] if own == -16.0 && deep == 0.0 => Ok(()),
        _ => Err(format!("the Body box and a box with a Markdown field deeper inside have the top margins {m:?} px, wanted [-16, 0]")),
    }
}

/// The `control-markdown` step.
pub(crate) async fn markdown(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait("[data-testid=field-body-tab-preview][aria-selected=true]").await?;
    panes(a, "a field with text to open on Preview", "false|true").await?;
    a.click("[data-testid=field-body-tab-write]").await?;
    panes(a, "Write on a field that opened on Preview", "true|false").await?;
    // The text area was hidden when the page was drawn: shown now, it is as tall as its text, nothing cut off.
    a.wait_until(
        "the text area to fit its text",
        "(() => { const t = document.querySelector('[data-testid=field-body]'); return t.clientHeight > 100 && t.scrollHeight <= t.clientHeight + 2; })()",
    )
    .await?;
    filled_height(a).await?;
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-body-tab-write][aria-selected=true]").await?;
    panes(a, "an empty field to open on Write", "true|false").await?;
    steady(a).await?;
    band_pull(a).await?;
    let text = "# Self-test\n\nSome **bold** and *slanted* words.\n\n<script>window.__md = 1</script>\n\n[bad](javascript:window.__md=2) [good](https://example.com)";
    fill(a, "[data-testid=field-body]", text).await?;
    lined_up(a).await?;
    changed_mark(a).await?;
    a.click("[data-testid=field-body-tab-preview]").await?;
    panes(a, "the Preview tab to show the preview alone", "false|true").await?;
    drawn(a).await?;
    preview_look(a).await?;
    a.click("[data-testid=field-body-tab-write]").await?;
    panes(a, "the Write tab to show the text alone", "true|false").await?;
    controls_exist(a, "on the Write tab").await?;
    by_shortcut(a).await?;
    controls_exist(a, "on the Preview tab").await?;
    side_by_side(a).await?;
    resized(a).await?;
    Ok("a Markdown field with text opens on Preview (its Write tab shows the whole text), an empty one on Write; the Preview tab shows a heading, bold and italics alone, without the text (a script in the text is shown as text and never runs, a javascript: link is no link, an https link is); Write shows the text alone; Ctrl+Alt+P and ⌘⌥P switch (also on an Arabic layout, where the P key types another letter), announce the tab and move the focus to it, and Ctrl+Shift+P is left to the browser; every `aria-controls` of the tabs names an element on the page, on the Write tab too; the field follows a resize of the window (the Side by side menu comes and goes); the tabs line up with the label; an empty field is as tall on Write as on Preview and the guide link stays on one line; the preview has the corners of the text area and no top margin; Side by side, off at first, is a switch row in the field's menu that says Off or On, shows both under a heading each, with the menu at the end, and goes back from the same menu".into())
}
