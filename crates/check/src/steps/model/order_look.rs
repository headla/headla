//! The look and the touch of the drag of issue #490: the handle is at least 44 px on a phone and a long press on a field's row drags it
//! (the page does not scroll while the row is held), and the pictures of the handle, of a row being dragged and of the drop line, in the
//! light and the dark theme at 1440 and 390 px, when the run names a folder for them (`HEADLA_CHECK_SHOTS`).

use crate::driver::Admin;
use crate::target::Target;
use serde_json::Value;
use std::time::Duration;

fn handle(name: &str) -> String {
    format!("[data-testid=sort-handle-{name}]")
}

fn row(kind: &str, name: &str) -> String {
    format!("[data-testid={kind}-row][data-id={name}]")
}

/// The fields of `coll` in the API's order.
async fn fields_of(t: &Target, token: &str, coll: &str) -> Vec<String> {
    let list = t.data(token, "GET", &format!("/fields/{coll}"), Value::Null).await;
    list.as_array().map(|l| l.iter().filter_map(|f| f["field"].as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The size of the handle of `name`: (width, height).
async fn size_of(a: &Admin, name: &str) -> Result<(f64, f64), String> {
    let r: Vec<f64> = a.eval(&format!("(() => {{ const e = document.querySelector('{}'), r = e.getBoundingClientRect(), p = getComputedStyle(e, '::after'); return [Math.max(r.width, parseFloat(p.width) || 0), Math.max(r.height, parseFloat(p.height) || 0)]; }})()", handle(name))).await?;
    Ok((r[0], r[1]))
}

/// How far the page and its scrolling areas are scrolled: the sum, so that any scroll is seen.
const SCROLLED: &str = "scrollY + [...document.querySelectorAll('main, .dt-scroll')].reduce((s, e) => s + e.scrollTop, 0)";

/// Issue #1306: what the handle of one field draws on a phone at each text size. For every size: how far its right edge reaches past its
/// 44 px cell, how far its left edge lies from the cell's start (the card's padding, 16 px at every size), and, with the held look on,
/// whether the touch borders above and below stay transparent and the fill stays inside the padding box (no thick bars, no 44 px fill).
fn geometry(name: &str) -> String {
    format!("(() => {{ const e = document.querySelector('{h}'), c = e.closest('.dt-handle-cell'), out = [], old = document.documentElement.dataset.textSize; \
      for (const size of ['small', 'default', 'large', 'larger']) {{ document.documentElement.dataset.textSize = size; e.classList.add('held'); \
        const r = e.getBoundingClientRect(), k = c.getBoundingClientRect(), s = getComputedStyle(e); \
        out.push([size, Math.round((r.right - k.right) * 10) / 10, Math.round((r.left - k.left) * 10) / 10, s.borderTopColor, s.backgroundClip]); e.classList.remove('held'); }} \
      if (old === undefined) delete document.documentElement.dataset.textSize; else document.documentElement.dataset.textSize = old; return out; }})()", h = handle(name))
}

/// Issue #1306: the focus ring of the handle on a phone, read with the keyboard focus on it and the held look on.
const RING: &str = "(() => { const e = document.querySelector(HANDLE); e.classList.add('held'); e.focus(); const s = getComputedStyle(e).boxShadow; \
  const on = e.matches(':focus-visible'); e.classList.remove('held'); return [on, s]; })()";

/// Whether a focus ring read by `RING` is wrong: the handle must be focus-visible and draw a 2 px inset ring, held or not.
fn ring_fault(on: bool, shadow: &str) -> Option<String> {
    (!on || !shadow.contains("inset") || !shadow.contains(" 2px")).then(|| format!("the held handle has no 2 px focus ring on a phone (focus-visible {on}, shadow {shadow})"))
}

/// What `geometry` found that is wrong, as one sentence each.
fn geometry_faults(rows: &[(String, f64, f64, String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (size, over, start, border, clip) in rows {
        if *over > 0.5 {
            out.push(format!("at text size {size} the handle reaches {over} px past its 44 px cell"));
        }
        if (start - 16.0).abs() > 0.5 {
            out.push(format!("at text size {size} the handle starts {start} px from its cell, not 16 px"));
        }
        if !(border.contains(", 0)") || border == "transparent") || clip != "padding-box" {
            out.push(format!("at text size {size} the held handle has a {border} border and fills to {clip}"));
        }
    }
    out
}

/// On a phone the handle is at least 44 px square, and a finger that rests on a row picks it up and drops it two places up while the
/// page stays where it is. Leaves the window as it was.
pub async fn phone(a: &Admin, t: &Target, token: &str, coll: &str) -> Result<String, String> {
    let (w, h): (u32, u32) = (a.eval("innerWidth").await?, a.eval("innerHeight").await?);
    a.resize(390, 844).await?;
    let done = async {
        let before = fields_of(t, token, coll).await;
        let page = format!("/admin/model/{coll}");
        a.goto(&page).await?;
        let moving = before[before.len() - 1].clone();
        // A row two places up: the finger stays in the middle of the window, away from its edges, where the list scrolls by itself.
        let near = before.len().saturating_sub(3).max(1);
        a.wait(&handle(&moving)).await?;
        a.settled().await?;
        let (hw, hh) = size_of(a, &moving).await?;
        if hw < 44.0 || hh < 44.0 {
            return Err(format!("the handle is {hw} x {hh} px on a phone, under 44 px"));
        }
        let rows: Vec<(String, f64, f64, String, String)> = a.eval(&geometry(&moving)).await?;
        let faults = geometry_faults(&rows);
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        // A key press first, so the focus that follows is a keyboard focus and the ring shows.
        a.press("Tab").await?;
        let (on, shadow): (bool, String) = a.eval(&RING.replace("HANDLE", &format!("{:?}", handle(&moving)))).await?;
        if let Some(fault) = ring_fault(on, &shadow) {
            return Err(fault);
        }
        a.eval::<bool>("(document.activeElement.blur(), true)").await?;
        let line = format!("{} [data-testid=field-phone-line]", row("field", &moving));
        // The press helper brings the pressed line to the middle of the window first; that is not a scroll of the hold, so it is done before the count.
        a.eval::<bool>(&format!("(document.querySelector({line:?}).scrollIntoView({{ block: 'center', behavior: 'instant' }}), true)")).await?;
        let scrolled: f64 = a.eval(SCROLLED).await?;
        a.touch_hold_onto(&line, &row("field", &before[near]), (0.5, 0.2), 700).await?;
        let mut want = before.clone();
        want.retain(|n| *n != moving);
        want.insert(near, moving.clone());
        let mut now = vec![];
        for _ in 0..60 {
            now = fields_of(t, token, coll).await;
            if now == want {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if now != want {
            return Err(format!("a long press on {moving} and a slide gave {now:?}, wanted {want:?}"));
        }
        let after: f64 = a.eval(SCROLLED).await?;
        if (after - scrolled).abs() > 1.0 {
            return Err(format!("the page scrolled {} px while a row was held", after - scrolled));
        }
        Ok(format!("on a phone the handle is {hw} x {hh} px and a long press picked {moving} up without scrolling the page; at every text size it stays in its cell, starts 16 px in and holds without bars"))
    }
    .await;
    a.resize(w, h).await?;
    done
}

/// Issue #1026: the tooltip of a drag handle, shown by hovering it and by the keyboard focus, says its name and the move hint; the tooltip
/// of an icon button with no description has the name only. Takes the 1440 px picture of the focused handle when the run names a folder.
/// Closest step: `phone` above (it also loads the fields page and looks at one handle); this one reads the tooltip, not the size.
pub async fn tooltip(a: &Admin, coll: &str) -> Result<String, String> {
    a.goto(&format!("/admin/model/{coll}")).await?;
    a.close_aside().await?;
    // The first field that can be moved (the key field has no handle).
    a.wait("[data-testid^=sort-handle-]").await?;
    let first: String = a.eval("document.querySelector('[data-testid^=sort-handle-]').dataset.testid.slice('sort-handle-'.length)").await?;
    let read = "(() => { const t = document.querySelector('#icon-tooltip'); \
        return t ? [t.firstChild.textContent, t.querySelector('[data-testid=tooltip-hint]')?.textContent ?? ''] : null; })()";
    a.hover(&handle(&first)).await?;
    a.wait("#icon-tooltip").await?;
    let hovered: Option<Vec<String>> = a.eval(read).await?;
    a.mouse_away().await?;
    a.wait_until("the tooltip goes when the pointer leaves", "!document.querySelector('#icon-tooltip')").await?;
    // A key press first, so the browser takes the focus that follows for a keyboard focus (the ring shows, so does the tooltip).
    a.press("Tab").await?;
    a.eval::<bool>(&format!("(document.querySelector({:?}).focus(), true)", handle(&first))).await?;
    a.wait("#icon-tooltip").await?;
    let focused: Option<Vec<String>> = a.eval(read).await?;
    if let Some(file) = crate::env::review_shot("drag-hint-light-1440") {
        a.screenshot(&file).await?;
    }
    if let Some(file) = crate::env::review_shot("drag-hint-light-390") {
        let (w, h): (u32, u32) = (a.eval("innerWidth").await?, a.eval("innerHeight").await?);
        a.resize(390, 844).await?;
        // The page is opened again at the phone's width, as the other phone pictures are: the table lays its columns out when it opens.
        a.goto(&format!("/admin/model/{coll}")).await?;
        a.close_aside().await?;
        a.wait(&handle(&first)).await?;
        a.settled().await?;
        // Blur first: focusing what has the focus already sends no event, so no tooltip.
        a.eval::<bool>(&format!("(document.activeElement.blur(), document.querySelector({:?}).focus(), true)", handle(&first))).await?;
        a.wait("#icon-tooltip").await?;
        a.screenshot(&file).await?;
        a.resize(w, h).await?;
    }
    for (how, got) in [("hovered", hovered), ("focused", focused)] {
        match got.as_deref() {
            Some([name, hint]) if name.starts_with("Move ") && hint.contains("Drag to move") && hint.contains("arrow keys") => {}
            other => return Err(format!("the tooltip of the {how} handle of {first} is {other:?}, wanted its name and the move hint")),
        }
    }
    a.press("Escape").await?;
    a.mouse_away().await?;
    let plain: Option<String> = a.eval("document.querySelector('.icon-btn[aria-label]:not([aria-description])')?.getAttribute('data-testid') ?? ''").await?;
    let plain = plain.filter(|p| !p.is_empty()).ok_or_else(|| "the page has no icon button without a description".to_string())?;
    a.hover(&format!("[data-testid={plain}]")).await?;
    a.wait("#icon-tooltip").await?;
    let extra: u32 = a.eval("document.querySelectorAll('#icon-tooltip [data-testid=tooltip-hint]').length").await?;
    if extra != 0 {
        return Err(format!("the tooltip of the icon button {plain}, which has no description, shows a hint line"));
    }
    Ok(format!("the tooltip of the handle of {first} shows its name and the move hint, hovered and focused; {plain} shows only its name"))
}

/// A picture of the fields and of the collections at rest and with a row held over the drop line.
async fn take(a: &Admin, name: &str, coll: &str) -> Result<(), String> {
    for (kind, page) in [("fields", format!("/admin/model/{coll}")), ("collections", "/admin/model".to_string())] {
        let one = if kind == "fields" { "field" } else { "collection" };
        a.goto(&page).await?;
        // The pictures show the page as the review sees it, with the right panel shut (an earlier step may have left it open).
        a.close_aside().await?;
        // The last row onto the row two places above it: a drop that changes the order, with both rows in the window.
        a.wait(&format!("[data-testid={one}-row]")).await?;
        let ids: Vec<String> = a.eval(&format!("[...document.querySelectorAll('[data-testid={one}-row]')].map(r => r.dataset.id)")).await?;
        let (Some(dragged), Some(onto)) = (ids.last(), ids.get(ids.len().saturating_sub(3))) else {
            return Err(format!("the {kind} list has no rows to drag"));
        };
        a.wait(&handle(dragged)).await?;
        a.mouse_away().await?;
        a.settled().await?;
        // The handle has its own column: it ends before the first name starts, so the names stand where their heading stands.
        let beside: String = a.eval(&format!("(() => {{ const h = document.querySelector({:?}), next = h.closest('.dt-cell').nextElementSibling; \
            if (!next) return 'no next cell'; const r = h.getBoundingClientRect().right, n = next.getBoundingClientRect().left; return r <= n + 0.5 ? '' : `the handle ends at ${{r}} px, the next cell starts at ${{n}} px`; }})()", handle(dragged))).await?;
        if !beside.is_empty() {
            return Err(format!("the handle of {dragged} is not in a column of its own before the first column of the {kind}: {beside}"));
        }
        if let Some(file) = crate::env::review_shot(&format!("{name}-{kind}")) {
            a.screenshot(&file).await?;
        }
        let end = a.drag_begin(&handle(dragged), &row(one, onto), (0.5, 0.2)).await?;
        tokio::time::sleep(Duration::from_millis(250)).await;
        let line: u32 = a.eval("document.querySelectorAll('.sort-drop-before, .sort-drop-after').length").await?;
        // The drop line is drawn above the held row (which follows the pointer onto the row the line is beside), or it would be hidden.
        let seen: bool = a.eval("(() => { const r = document.querySelector('.sort-drop-before, .sort-drop-after'), h = document.querySelector('.sort-held'); if (!r || !h) return false; \
            return parseInt(getComputedStyle(r, '::after').zIndex, 10) > parseInt(getComputedStyle(h).zIndex, 10); })()").await?;
        // The line runs between rows: the held row lies wholly on one side of it.
        let clear: bool = a.eval("(() => { const r = document.querySelector('.sort-drop-before, .sort-drop-after'), h = document.querySelector('.sort-held'); if (!r || !h) return false; \
            const b = r.getBoundingClientRect(), y = r.classList.contains('sort-drop-before') ? b.top : b.bottom, k = h.getBoundingClientRect(); \
            return y <= k.top + 0.5 || y >= k.bottom - 0.5; })()").await?;
        // The held row fills the gap the others leave: it lies over no other row, and the line is on its edge (no empty gap between them).
        let over: Vec<String> = a.eval(&format!("(() => {{ const h = document.querySelector('.sort-held'), k = h.getBoundingClientRect(); \
            return [...document.querySelectorAll('[data-testid={one}-row]')].filter(r => r !== h).filter(r => {{ const b = r.getBoundingClientRect(); \
            return Math.min(b.bottom, k.bottom) - Math.max(b.top, k.top) > 1; }}).map(r => r.dataset.id); }})()")).await?;
        let apart: f64 = a.eval("(() => { const r = document.querySelector('.sort-drop-before, .sort-drop-after'), k = document.querySelector('.sort-held').getBoundingClientRect(), \
            b = r.getBoundingClientRect(), y = r.classList.contains('sort-drop-before') ? b.top : b.bottom; return Math.min(Math.abs(y - k.top), Math.abs(y - k.bottom)); })()").await?;
        let lifted: u32 = a.eval("document.querySelectorAll('.sort-held').length").await?;
        if let Some(file) = crate::env::review_shot(&format!("{name}-{kind}-dragging")) {
            a.screenshot(&file).await?;
        }
        a.mouse_up(end).await?;
        if !clear {
            return Err(format!("with a {kind} row held the drop line runs through the held row"));
        }
        if !over.is_empty() || apart > 1.5 {
            return Err(format!("with a {kind} row held it lies over {over:?}, or the drop line is {apart} px from its edge"));
        }
        if line != 1 || lifted != 1 || !seen {
            return Err(format!("with a {kind} row held there are {lifted} held rows and {line} drop lines, not one of each, or the held row lies over the line (line seen: {seen})"));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok(())
}

/// The pictures, in the light and the dark theme at 1440 and 390 px (only when the run names a folder for them). The window and the
/// theme are as they were afterwards.
pub async fn pictures(a: &Admin, coll: &str) -> Result<(), String> {
    if crate::env::review_shot("drag").is_none() {
        return Ok(());
    }
    let (w, h): (u32, u32) = (a.eval("innerWidth").await?, a.eval("innerHeight").await?);
    let done = async {
        for (width, height) in [(1440, 900), (390, 844)] {
            a.resize(width, height).await?;
            for dark in [false, true] {
                a.set_media(dark, true).await?;
                let theme = if dark { "dark" } else { "light" };
                take(a, &format!("drag-{theme}-{width}"), coll).await?;
            }
        }
        Ok(())
    }
    .await;
    a.set_media(false, false).await?;
    a.resize(w, h).await?;
    done
}

#[cfg(test)]
mod tests {
    use super::{geometry_faults, ring_fault};

    fn row(size: &str, over: f64, start: f64, border: &str, clip: &str) -> (String, f64, f64, String, String) {
        (size.into(), over, start, border.into(), clip.into())
    }

    // Issue #1306: each of the three measured things fails on its own, and the clean look reports nothing.
    #[test]
    fn the_handle_geometry_names_each_fault() {
        let clean = row("larger", 0.0, 16.0, "rgba(0, 0, 0, 0)", "padding-box");
        assert!(geometry_faults(&[clean]).is_empty());
        assert_eq!(geometry_faults(&[row("larger", 13.0, 16.0, "rgba(0, 0, 0, 0)", "padding-box")]).len(), 1);
        assert_eq!(geometry_faults(&[row("larger", 0.0, 20.8, "rgba(0, 0, 0, 0)", "padding-box")]).len(), 1);
        assert_eq!(geometry_faults(&[row("large", 0.0, 16.0, "rgb(1, 2, 3)", "padding-box")]).len(), 1);
        assert_eq!(geometry_faults(&[row("large", 0.0, 16.0, "rgba(0, 0, 0, 0)", "border-box")]).len(), 1);
    }

    // Issue #1306: closest test is the one above; it reads rows of numbers, this one reads the ring's computed shadow.
    #[test]
    fn the_focus_ring_of_the_held_handle_is_named_when_it_is_lost() {
        assert!(ring_fault(true, "rgb(0, 0, 255) 0px 0px 0px 2px inset").is_none());
        assert!(ring_fault(true, "rgb(0, 0, 255) 0px 0px 0px 1px inset").is_some());
        assert!(ring_fault(false, "rgb(0, 0, 255) 0px 0px 0px 2px inset").is_some());
        assert!(ring_fault(true, "none").is_some());
    }
}
