//! A table that scrolls sideways shows it (issue #1220): while more columns lie under a pinned edge, that edge shows a line and a soft
//! shadow, and a table that fits shows none. Part of the `table` step.
//!
//! Closest existing check: `scrolling` in `datatable.rs`. It makes the same kind of overflow (a wide pinned Title) and scrolls to the end,
//! but it reads positions, not looks, and that file is at the size limit, so this check has its own file and its own overflow (Slug at 600 px).

use super::datatable::{close_menu, mouse, open_menu, width_of};
use super::table_menu_theme::{restore_theme, set_theme, theme_now};
use crate::driver::Admin;

/// What an edge cue is made of: its soft shadow and its line (a colour times the opacity of its pseudo-element), read from the first row's cell. `none` when the cell is not there.
/// The alpha of a colour is the number after its `/` or its fourth number (a mixed colour reads `color(srgb 0 0 0 / 0.22)`); `rgb(..)` without one is opaque.
const ALPHA: &str = "const alpha = c => { const slash = (c || '').match(/\\/\\s*([\\d.]+)/); if (slash) return parseFloat(slash[1]); const n = (c || '').match(/[\\d.]+/g) || []; return n.length >= 4 ? parseFloat(n[3]) : (n.length === 3 ? 1 : 0); }; \
    const shadow = el => el ? alpha((getComputedStyle(el).boxShadow.match(/(?:rgba?|color)\\([^)]*\\)/) || [''])[0]) : 'none'; \
    const line = (el, pseudo) => { if (!el) return 'none'; const st = getComputedStyle(el, pseudo); return alpha(st.backgroundColor) * parseFloat(st.opacity); }; ";

/// The cue at the preview cell's start edge and at the last pinned start cell's end edge: "preview shadow/line | start shadow/line".
const CUES: &str = "(() => { %ALPHA% const p = document.querySelector('.dt-body-row .dt-preview'); const s = document.querySelector('.dt-body-row .dt-cell.pinned-last'); \
    const on = v => v === 'none' ? 'none' : (v > 0.05 ? 'on' : 'off'); \
    return 'preview ' + on(shadow(p)) + '/' + on(line(p, '::after')) + ' | start ' + on(shadow(s)) + '/' + on(line(s, '::after')); })()";

/// At the scroll position `at` ("0", "end" or a number of px): scroll there and say which cues are drawn.
fn scrolled_to(at: &str) -> String {
    let to = if at == "end" { "box.scrollWidth".to_string() } else { at.to_string() };
    format!("(() => {{ const box = document.querySelector('.dt-scroll'); box.scrollLeft = {to}; return true; }})()")
}

/// Every row's preview button is on top at its centre, and its cell and button are opaque: nothing of the row shows through (a badge
/// of the same height slides under the button when the list scrolls). The hit at the button's centre stands for the pixel there.
const BUTTON_ON_TOP: &str = "(() => { %ALPHA% const faults = []; [...document.querySelectorAll('.dt-body-row')].forEach((row, n) => { \
    const cell = row.querySelector('.dt-preview'), btn = cell?.querySelector('button'); if (!btn) return; const r = btn.getBoundingClientRect(); \
    const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
    if (!hit || !btn.contains(hit)) faults.push('row ' + (n + 1) + ': ' + (hit ? hit.className || hit.tagName : 'nothing') + ' is over the button'); \
    if (alpha(getComputedStyle(cell).backgroundColor) < 1 || alpha(getComputedStyle(btn).backgroundColor) < 1) faults.push('row ' + (n + 1) + ': see-through'); }); \
    return faults.slice(0, 3).join('; '); })()";

/// Scroll until a badge of a row lies under the point 3 px inside the start of that row's preview button (off its eye icon). Gives
/// [x, y, r, g, b, scroll] with x and y relative to the table card, r g b the button's own colour; `null` when no badge ever gets there.
const BADGE_UNDER_BUTTON: &str = "(() => { const box = document.querySelector('.dt-scroll'), card = document.querySelector('[data-testid=table-card]'); \
    for (let at = 0; at <= box.scrollWidth; at += 12) { box.scrollLeft = at; \
      for (const row of document.querySelectorAll('.dt-body-row')) { const btn = row.querySelector('.dt-preview button'); if (!btn) continue; \
        const r = btn.getBoundingClientRect(), x = r.left + 3, y = r.top + r.height / 2; \
        const under = [...row.querySelectorAll('.badge')].some(b => { const q = b.getBoundingClientRect(); return q.left <= x && x <= q.right && q.top <= y && y <= q.bottom; }); \
        if (!under) continue; const c = (getComputedStyle(btn).backgroundColor.match(/[\\d.]+/g) || []).map(Number); const k = card.getBoundingClientRect(); \
        return [x - k.left, y - k.top, c[0], c[1], c[2], box.scrollLeft]; } } return null; })()";

/// Which way the shadows of the two edges point, as the x offset of each in pixels: "start 3 | preview -3". The offset is there whatever the
/// scroll position, so this reads a wrong side without scrolling. `dir` is the writing direction to draw in, `narrow` marks the card as the
/// two-line layout (`data-narrow`) for the moment of the read; both are put back at once.
fn sides_js(dir: &str, narrow: bool) -> String {
    format!(
        "(() => {{ const root = document.documentElement, was = root.getAttribute('dir'), card = document.querySelector('.dt'), had = card.hasAttribute('data-narrow'); \
        root.setAttribute('dir', {dir:?}); if ({narrow}) card.setAttribute('data-narrow', ''); \
        const x = el => {{ const m = (el ? getComputedStyle(el).boxShadow : '').match(/(-?[\\d.]+)px\\s+0px\\s+[\\d.]+px\\s+-[\\d.]+px/); return m ? parseFloat(m[1]) : null; }}; \
        const out = 'start ' + x(document.querySelector('.dt-body-row .dt-cell.pinned-last')) + ' | preview ' + x(document.querySelector('.dt-body-row .dt-preview')); \
        if (was === null) root.removeAttribute('dir'); else root.setAttribute('dir', was); if ({narrow} && !had) card.removeAttribute('data-narrow'); return out; }})()"
    )
}

/// The shadows point away from the pinned columns' side in both writing directions, and in the narrow card that takes a phone's layout.
async fn shadow_sides(a: &Admin) -> Result<(), String> {
    for (dir, narrow, want) in [("ltr", false, "start 3 | preview -3"), ("rtl", false, "start -3 | preview 3"), ("ltr", true, "start 3 | preview -3"), ("rtl", true, "start -3 | preview 3")] {
        let got: String = a.eval(&sides_js(dir, narrow)).await?;
        if got != want {
            return Err(format!("edge_cue: the shadows read {got:?} in {dir}{}, not {want:?}", if narrow { " in a narrow card" } else { "" }));
        }
    }
    Ok(())
}

/// A selected row in the dark theme, whose tint is see-through (issue #1321): the button and its cell still hide the row under them.
async fn selected_row_in_dark(a: &Admin) -> Result<(), String> {
    const BOX: &str = "[data-testid=item-row] [data-testid=select-row]";
    a.click(BOX).await?;
    let before = theme_now(a).await?;
    set_theme(a, "dark").await?;
    let covered = async {
        a.settled().await?;
        a.eval::<String>(&BUTTON_ON_TOP.replace("%ALPHA%", ALPHA)).await
    }
    .await;
    restore_theme(a, &before).await?;
    a.click(BOX).await?;
    let covered = covered?;
    if covered.is_empty() { Ok(()) } else { Err(format!("edge_cue: in the dark theme a selected row shows through the preview cell: {covered}")) }
}

/// The columns of an Activity card on a phone stand under each other, so a pinned one has no offset, no shadow and no edge line (issue #1321):
/// the faults of the first card, empty when all is well. The offset is read, not taken from the position: the second pinned column (Action)
/// would be shifted by the width of the first if `inset-inline-start: auto` of the card went.
const ACTIVITY_CARD: &str = "(() => { const row = document.querySelector('[data-testid=activity-row]'); if (!row) return 'no row'; \
    const pinned = [...row.querySelectorAll(':scope > .dt-cell.pinned')]; if (pinned.length < 2) return 'fewer than two pinned cells in the card'; \
    return pinned.map(c => { const s = getComputedStyle(c), line = getComputedStyle(c, '::after'); \
      const off = s.insetInlineStart, shifted = off !== 'auto' && parseFloat(off) !== 0; \
      return (s.position !== 'relative' ? 'position ' + s.position + '; ' : '') + (shifted ? 'offset ' + off + '; ' : '') + (s.boxShadow !== 'none' ? 'shadow ' + s.boxShadow + '; ' : '') + (line.display !== 'none' ? 'an edge line; ' : ''); }) \
    .filter(Boolean).join(' | '); })()";

/// Pin When on the Activity list, look at a phone card, and put the list back.
pub(super) async fn activity_card(a: &Admin) -> Result<String, String> {
    std::fs::create_dir_all("shots/review-1321").map_err(|e| e.to_string())?;
    a.resize(1280, 800).await?;
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    open_menu(a).await?;
    a.click("[data-testid=col-pin-timestamp]").await?;
    a.click("[data-testid=col-pin-action]").await?;
    close_menu(a).await?;
    let card = async {
        a.resize(390, 844).await?;
        a.settled().await?;
        let faults: String = a.eval(ACTIVITY_CARD).await?;
        if !faults.is_empty() {
            return Err(format!("pinned When and Action in an Activity card: {faults}"));
        }
        a.screenshot(std::path::Path::new("shots/review-1321/activity-pinned-390.png")).await
    }
    .await;
    a.resize(1280, 800).await?;
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    card.map(|()| "pinned When and Action in a phone's Activity card have no offset, shadow or edge line".into())
}

/// Give Slug 600 px by dragging its edge, so the list overflows at 920 px for certain.
async fn widen_slug(a: &Admin) -> Result<(), String> {
    let now: f64 = a.eval(&width_of("slug")).await?;
    let to = 300 + (600.0 - now).round() as i64;
    a.eval::<bool>(&mouse("[data-testid=resize-slug]", "mousedown", 300)).await?;
    a.wait("[data-testid=resize-overlay]").await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mousemove", to)).await?;
    a.eval::<bool>(&mouse("[data-testid=resize-overlay]", "mouseup", to)).await?;
    a.wait_until("the table to scroll sideways", "(() => { const b = document.querySelector('.dt-scroll'); return b.scrollWidth > b.clientWidth + 100; })()").await
}

/// Scroll to `at` and wait until the cues read `want` (the scroll position drives them one frame later).
async fn expect_cues(a: &Admin, at: &str, want: &str) -> Result<(), String> {
    a.eval::<bool>(&scrolled_to(at)).await?;
    let js = CUES.replace("%ALPHA%", ALPHA);
    if a.wait_until(&format!("the cues at {at}"), &format!("{js} === {want:?}")).await.is_err() {
        let got: String = a.eval(&js).await?;
        return Err(format!("edge_cue at scroll {at}: {got}, not {want}"));
    }
    Ok(())
}

/// The cues in a list that fits, then in one that overflows at its start, in its middle and at its end; the button stays on top.
pub(super) async fn edge_cue(a: &Admin) -> Result<String, String> {
    open_menu(a).await?;
    a.click("[data-testid=col-pin-title]").await?;
    close_menu(a).await?;
    a.resize(1440, 900).await?;
    a.settled().await?;
    let fits: bool = a.eval("(() => { const b = document.querySelector('.dt-scroll'); return b.scrollWidth <= b.clientWidth + 1; })()").await?;
    let fitting = if fits { expect_cues(a, "0", "preview off/off | start off/off").await } else { Err("edge_cue: the list at 1440 px does not fit".into()) };
    a.resize(920, 700).await?;
    a.settled().await?;
    let wide = overflowing(a).await;
    open_menu(a).await?;
    a.click("[data-testid=columns-reset]").await?;
    close_menu(a).await?;
    a.resize(1280, 800).await?;
    fitting.and(wide)?;
    Ok("the preview cell and the last pinned cell show a line and a shadow only while columns lie under that edge, none in a list that fits, and the button is never see-through".into())
}

async fn overflowing(a: &Admin) -> Result<(), String> {
    widen_slug(a).await?;
    expect_cues(a, "0", "preview on/on | start off/off").await?;
    shot(a, "start").await?;
    expect_cues(a, "150", "preview on/on | start on/on").await?;
    shot(a, "middle").await?;
    shadow_sides(a).await?;
    // The cue is a scroll state, not motion: with reduced motion it is the same.
    a.set_media(false, true).await?;
    let reduced = expect_cues(a, "150", "preview on/on | start on/on").await;
    a.set_media(false, false).await?;
    reduced?;
    badge_hidden(a).await?;
    let covered: String = a.eval(&BUTTON_ON_TOP.replace("%ALPHA%", ALPHA)).await?;
    expect_cues(a, "end", "preview off/off | start on/on").await?;
    shot(a, "end").await?;
    let covered_end: String = a.eval(&BUTTON_ON_TOP.replace("%ALPHA%", ALPHA)).await?;
    if !covered.is_empty() || !covered_end.is_empty() {
        return Err(format!("edge_cue: the preview button is not on top: {covered} {covered_end}"));
    }
    selected_row_in_dark(a).await?;
    Ok(())
}

/// With a badge under the button, the picture's pixel at that point is the button's own colour (an `opacity` on the button, its cell or its
/// row lets the badge show and fails here). The card is 12 px inside its picture's margin; the picture may be drawn at another scale.
async fn badge_hidden(a: &Admin) -> Result<(), String> {
    let found: Option<Vec<f64>> = a.eval(BADGE_UNDER_BUTTON).await?;
    let [x, y, r, g, b, at] = found.ok_or("edge_cue: no badge ever lies under a preview button")?[..] else { return Err("edge_cue: unreadable badge point".into()) };
    a.settled().await?;
    let file = format!("shots/review-1220/cue-badge-{at}.png");
    a.screenshot_of("document.querySelector('[data-testid=table-card]')", std::path::Path::new(&file)).await?;
    let card: f64 = a.eval("document.querySelector('[data-testid=table-card]').getBoundingClientRect().width").await?;
    let img = crate::compare::decode(&std::fs::read(&file).map_err(|e| e.to_string())?)?;
    let scale = img.width as f64 / (card + 24.0);
    let (px, py) = (((x + 12.0) * scale) as usize, ((y + 12.0) * scale) as usize);
    let i = (py.min(img.height - 1) * img.width + px.min(img.width - 1)) * 4;
    let got = &img.rgba[i..i + 3];
    if got.iter().zip([r, g, b]).any(|(&p, w)| (f64::from(p) - w).abs() > 2.0) {
        return Err(format!("edge_cue: a badge shows through the preview button at scroll {at}: pixel {got:?}, button rgb({r}, {g}, {b})"));
    }
    Ok(())
}

/// One picture of the list at a scroll position, for the review.
async fn shot(a: &Admin, name: &str) -> Result<(), String> {
    a.settled().await?;
    a.screenshot_of("document.querySelector('[data-testid=table-card]')", std::path::Path::new(&format!("shots/review-1220/cue-{name}.png"))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scroll_to_the_end_uses_the_boxs_own_width() {
        assert!(scrolled_to("end").contains("box.scrollLeft = box.scrollWidth"));
        assert!(scrolled_to("150").contains("box.scrollLeft = 150"));
        // The same kind of reader, for the sides: it draws in the direction asked for and puts the page back.
        let rtl = sides_js("rtl", true);
        assert!(rtl.contains("setAttribute('dir', \"rtl\")") && rtl.contains("setAttribute('data-narrow', '')"));
        assert!(sides_js("ltr", false).contains("if (false) card.setAttribute"), "a wide card is left as it is");
    }
}
