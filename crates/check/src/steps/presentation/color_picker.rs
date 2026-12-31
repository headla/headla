//! The colour picker of the Colour control (issue #246): a colour is picked by dragging in the area and on the hue strip with the
//! mouse, by the arrow keys (Tab goes from the area to the hue strip), and by a finger on a phone; the API holds the hex that was
//! picked, and that colour is first among the colours used last when the form opens again. The picker opens in a popover from
//! the colour square (a click, or Enter with the focus going to the area; Escape closes it and gives the focus back), so the
//! closed field is as high as a text field. In the open popover every part starts at one left edge and has one width, the
//! steps between the parts are even, and the focus ring and the ring of the chosen colour stay inside their boxes. At 390 px
//! the strip is a 44 px target with a track and thumbs of at least 28 px, and nothing scrolls sideways. The popover has a title
//! and a close button, the colour now is not written again beside Done, a wide window has no hex box in the popover, and at 390 px the
//! hex box is in it, 44 px high, and the strip's thumb is the same size as the area's marker (issue #363).
//!
//! The closest test is `typed-entry` (`items/typed_entry.rs`), which makes a collection with a colour field and saves a typed colour;
//! it is not extended because it is at 282 of its 300 lines and its collection has no presets, so this step is a file of its own.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("color-picker", 397, |c, r| {
    if let Some(a) = c.admin {
        match run(a, c.target).await {
            Ok(d) => r.record("color-picker", true, d),
            Err(e) => r.record("color-picker", false, format!("{e} (at {})", a.path().await)),
        }
    }
});

const COLLECTION: &str = "paint_pots";
const NEW: &str = "/admin/content/paint_pots/new";
const AREA: &str = "[data-testid=field-tint-picker-area]";
const HUE: &str = "[data-testid=field-tint-picker-hue]";
const OPEN: &str = "[data-testid=field-tint-open]";

/// Open the picker with a click on the colour square.
async fn open(a: &Admin) -> Result<(), String> {
    a.click(OPEN).await?;
    a.wait(AREA).await
}

/// The collection: a name and a colour with two presets.
async fn make(t: &Target, token: &str) -> Result<(), String> {
    let tint = json!({"field": "tint", "type": "string",
        "meta": {"control": "color", "control_options": {"presets": ["#0e9f8e", "#d6336c"]}}});
    let body = json!({"collection": COLLECTION, "fields": [{"field": "name", "type": "string"}, tint]});
    t.make_collection(token, body).await?;
    Ok(())
}

/// Wait until the colour box holds `want`.
async fn holds(a: &Admin, how: &str, want: &str) -> Result<(), String> {
    let js = format!("document.querySelector('[data-testid=field-tint-text]')?.value === {want:?}");
    if a.wait_until(how, &js).await.is_err() {
        let got: String = a.eval("document.querySelector('[data-testid=field-tint-text]')?.value ?? 'no box'").await?;
        return Err(format!("{how} gave {got:?}, not {want}"));
    }
    Ok(())
}

/// Drag with the mouse: past the top right corner of the area (full colour: the drag goes on outside the area), then the hue strip
/// to its middle (cyan).
async fn dragging(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    closed(a).await?;
    open(a).await?;
    a.drag(AREA, (0.5, 0.5), (1.3, -0.3)).await?;
    holds(a, "dragging past the top right corner of the area", "#ff0000").await?;
    a.drag(HUE, (0.1, 0.5), (0.5, 0.5)).await?;
    holds(a, "dragging the hue strip to its middle", "#00ffff").await?;
    let now: String = a.text_attr(HUE, "aria-valuenow").await?;
    if now != "180" {
        return Err(format!("the hue strip says {now}, not 180"));
    }
    Ok("dragging past the top right corner of the area gave #ff0000 and the hue strip to its middle #00ffff (hue 180)".into())
}

/// The keys: Page Down five times in the area (brightness 50 %), Tab to the hue strip, Page Down six times (hue 120).
async fn keys(a: &Admin) -> Result<String, String> {
    a.press("Escape").await?;
    a.wait_until("the picker closed by Escape", &format!("!document.querySelector({AREA:?})")).await?;
    let back: bool = a.eval(&format!("document.activeElement === document.querySelector({OPEN:?})")).await?;
    if !back {
        return Err("Escape did not give the focus back to the colour square".into());
    }
    a.press("Enter").await?;
    a.wait_until("Enter on the colour square moves the focus to the area", &format!("document.activeElement === document.querySelector({AREA:?})")).await?;
    for _ in 0..5 {
        a.press("PageDown").await?;
    }
    holds(a, "Page Down five times in the area", "#008080").await?;
    a.press("Tab").await?;
    let on_hue: bool = a.eval(&format!("document.activeElement === document.querySelector({HUE:?})")).await?;
    if !on_hue {
        return Err("Tab from the area did not reach the hue strip".into());
    }
    for _ in 0..6 {
        a.press("PageDown").await?;
    }
    holds(a, "Page Down six times on the hue strip", "#008000").await?;
    let before: String = a.text_attr(AREA, "aria-valuetext").await?;
    a.eval::<bool>(&format!("(document.querySelector({AREA:?}).focus(), true)")).await?;
    a.press("ArrowUp").await?;
    let after: String = a.text_attr(AREA, "aria-valuetext").await?;
    let now = a.text_attr(AREA, "aria-valuenow").await?;
    if before == after || !now.is_empty() {
        return Err(format!("the area speaks {before:?} before and {after:?} after ArrowUp, or still has aria-valuenow"));
    }
    a.press("ArrowDown").await?;
    Ok("Escape closed the picker and Enter opened it on the area; Page Down five times in the area gave #008080, Tab reached the hue strip and Page Down six times there gave #008000".into())
}

/// Save, read the item through the API, and find the colour first among the colours used last in a new form.
async fn saving(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.press("Escape").await?;
    a.type_into("[data-testid=field-name]", "picked").await?;
    a.click("[data-testid=save]").await?;
    a.wait_until("the table", &format!("location.pathname === '/admin/content/{COLLECTION}'")).await?;
    let rows = t.call(Request::new("GET", &format!("/items/{COLLECTION}")).token(Some(token))).await;
    let tint = rows.data()[0]["tint"].as_str().unwrap_or("").to_string();
    if tint != "#008000" {
        return Err(format!("the API holds {tint:?}, not #008000: {}", rows.text));
    }
    let id = rows.data()[0]["id"].to_string();
    a.goto(&format!("/admin/content/{COLLECTION}/{}", id.trim_matches('"'))).await?;
    open(a).await?;
    a.press("PageUp").await?;
    a.wait_until("a picked colour makes Save of a saved item ready", "!document.querySelector('[data-testid=save]').disabled").await?;
    a.goto(NEW).await?;
    open(a).await?;
    a.wait("[data-testid='field-tint-recent'] button").await?;
    let first = a.text_attr("[data-testid='field-tint-recent'] button", "data-testid").await?;
    // The PageUp on the saved item is its own pick (#009a00) and comes first; the colour saved before it stays in the list.
    let kept_saved: bool = a.eval("!!document.querySelector(\"[data-testid='field-tint-recent-#008000']\")").await?;
    if first != "field-tint-recent-#009a00" || !kept_saved {
        return Err(format!("the first colour used last is {first}, not #009a00, or #008000 is gone from the list"));
    }
    // Every key step is its own pick: five area steps and six hue steps leave more than one colour in the list.
    let kept: i64 = a.eval("document.querySelectorAll(\"[data-testid='field-tint-recent'] button\").length").await?;
    if kept < 4 {
        return Err(format!("only {kept} colours are kept after eleven separate key steps; each step should stay"));
    }
    laid_out(a, "at 1440 px").await?;
    Ok("the API holds #008000, a colour picked on the saved item makes Save ready, a new form shows the last pick first and the saved colour after it, and the open picker is laid out evenly".into())
}

/// The closed field: no popover, and the colour box as high as the name box.
const CLOSED: &str = "(() => { if (document.querySelector('[data-testid=field-tint-panel]')) return 'the picker is open before it is asked for'; \
    const h = s => document.querySelector(s).getBoundingClientRect().height; \
    const tint = h('#' + document.querySelector('[data-testid=field-tint-text]').id + '-box'), name = h('[data-testid=field-name]'); \
    return Math.abs(tint - name) > 1 ? `the colour box is ${tint} px high, the name box ${name} px` : ''; })()";

async fn closed(a: &Admin) -> Result<(), String> {
    a.wait(OPEN).await?;
    let fault: String = a.eval(CLOSED).await?;
    if fault.is_empty() { Ok(()) } else { Err(fault) }
}

/// The open popover, the area focused and a colour of the last row chosen: one left edge and one width for every part, even steps
/// between them (the hue strip measured by its track), rings inside their boxes; at a phone's width the touch sizes too.
const LAYOUT: &str = "(() => { const q = s => document.querySelector(s), r = s => q(s).getBoundingClientRect(); \
    const parts = ['[data-testid=field-tint-picker-area]', '.cp-hue-bar', '[data-testid=field-tint-preset]', '[data-testid=field-tint-recent]'].map(r); \
    const labels = [...document.querySelectorAll('.color-panel .color-choices-label')].map(e => e.getBoundingClientRect()); \
    const faults = []; \
    if (parts.some(p => Math.abs(p.left - parts[0].left) > 1)) faults.push(`left edges ${parts.map(p => p.left).join(', ')}`); \
    if (parts.slice(0, 2).some(p => Math.abs(p.width - parts[0].width) > 1)) faults.push(`widths ${parts.map(p => p.width).join(', ')}`); \
    const steps = [labels[0].top - parts[1].bottom, labels[1].top - parts[2].bottom, parts[1].top - parts[0].bottom]; \
    if (steps.some(g => Math.abs(g - steps[0]) > 1)) faults.push(`steps ${steps.join(', ')}`); \
    const area = getComputedStyle(q('[data-testid=field-tint-picker-area]')); \
    if (parseFloat(area.outlineOffset) > -parseFloat(area.outlineWidth)) faults.push(`focus ring at ${area.outlineOffset} outside the area`); \
    const on = q('.color-panel .swatch[aria-pressed=true]'), off = q('.color-panel .swatch[aria-pressed=false]'); \
    if (!on || !off) faults.push('no chosen and no other colour'); \
    else { const a = on.getBoundingClientRect(), b = off.getBoundingClientRect(), s = getComputedStyle(on); \
      if (Math.abs(a.width - b.width) > 0.5 || Math.abs(a.left - parts[0].left) > 1) faults.push(`chosen dot ${a.width} px at ${a.left}`); \
      if (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) faults.push('the chosen dot has a ring outside it'); \
      if (s.borderColor === getComputedStyle(off).borderColor && s.boxShadow === getComputedStyle(off).boxShadow) faults.push(`the chosen dot's border ${s.borderColor} and shadow are the same as an unchosen dot's`); } \
    if (q('.color-now')) faults.push('the colour now is written again under the hex box'); \
    if (!q('[data-testid=field-tint-panel-title]')?.textContent.trim()) faults.push('the popover has no title'); \
    if (!q('[data-testid=field-tint-close]')) faults.push('the popover has no close button'); \
    if (innerWidth > 600 && q('[data-testid=field-tint-panel-text]').getBoundingClientRect().height > 0) faults.push('the hex box is in the popover on a wide window'); \
    if (innerWidth <= 600) { \
      const hue = r('[data-testid=field-tint-picker-hue]'), bar = parts[1], thumb = r('.cp-hue .cp-marker'), mark = r('.cp-area .cp-marker'), btn = r('[data-testid=field-tint-open]'); \
      if (hue.height < 44 || bar.height < 28 || thumb.height < 28 || mark.height < 28) faults.push(`strip ${hue.height}, track ${bar.height}, thumb ${thumb.height}, marker ${mark.height} px`); \
      if (thumb.width > 28 || Math.abs(thumb.width - mark.width) > 1) faults.push(`the strip's thumb is ${thumb.width} px, the area's marker ${mark.width} px`); \
      if (r('[data-testid=field-tint-close]').height < 44 || r('[data-testid=field-tint-panel-text]').height < 44) faults.push('the close button or the hex box is under 44 px'); \
      if ([...document.querySelectorAll('.color-panel .swatch')].some(s => s.getBoundingClientRect().width < 44 || s.getBoundingClientRect().height < 44)) faults.push('a colour dot is under 44 px'); \
      const inside = ['[data-testid=field-tint-close]', '[data-testid=field-tint-panel-text]', '[data-testid=field-tint-done]', '.cp-area'].filter(x => r(x).right > innerWidth + 0.5 || r(x).left < -0.5); \
      if (inside.length) faults.push(`cut off at the edge of the sheet: ${inside.join(', ')}`); \
      if (btn.height < 44 || btn.width < 44) faults.push(`colour square ${btn.width}x${btn.height} px`); \
      const pop = r('[data-testid=field-tint-panel]'), done = r('[data-testid=field-tint-done]'); \
      if (pop.left > 0.5 || Math.abs(pop.right - innerWidth) > 1 || Math.abs(pop.bottom - innerHeight) > 1) faults.push(`sheet ${pop.left}-${pop.right} to ${pop.bottom}`); \
      if (getComputedStyle(q('.popover-scrim')).backgroundColor === 'rgba(0, 0, 0, 0)') faults.push('the page behind the sheet is not dimmed'); \
      if (done.height < 44 || done.bottom > innerHeight) faults.push(`Done ${done.height} px high, at ${done.bottom}`); } \
    const sq = r('[data-testid=field-tint-open]'); \
    if (sq.width < 24 || sq.height < 24 || !q('[data-testid=field-tint-open] svg')) faults.push(`the colour square ${sq.width}x${sq.height} px is no button`); \
    if (r('[data-testid=field-tint-open]').left > r('[data-testid=field-tint-text]').left) faults.push('the colour square is not before the text'); \
    if (document.scrollingElement.scrollWidth > innerWidth) faults.push(`the page is ${document.scrollingElement.scrollWidth} px wide`); \
    return faults.join('; '); })()";

/// Choose the first colour used last, focus the area and measure the open popover.
async fn laid_out(a: &Admin, at: &str) -> Result<(), String> {
    a.click("[data-testid='field-tint-recent'] button").await?;
    a.eval::<bool>(&format!("(document.querySelector({AREA:?}).focus(), true)")).await?;
    let faults: String = a.eval(LAYOUT).await?;
    if faults.is_empty() { Ok(()) } else { Err(format!("{at}: {faults}")) }
}

/// A finger on a phone: past the top right corner of the area, then the hue strip to its middle.
async fn touching(a: &Admin) -> Result<String, String> {
    a.goto(NEW).await?;
    closed(a).await?;
    open(a).await?;
    a.touch_drag(AREA, (0.3, 0.7), (1.2, -0.2)).await?;
    holds(a, "a finger past the top right corner of the area", "#ff0000").await?;
    a.touch_drag(HUE, (0.2, 0.5), (0.5, 0.5)).await?;
    holds(a, "a finger on the hue strip to its middle", "#00ffff").await?;
    laid_out(a, "at 390 px").await?;
    // The hex box types a colour into the field, and the close button closes the sheet and gives the focus back to the colour square (#442).
    a.set_value("[data-testid=field-tint-panel-text]", "#123456").await?;
    holds(a, "a colour typed in the hex box of the sheet", "#123456").await?;
    a.click("[data-testid=field-tint-close]").await?;
    a.wait_until("the close button closes the sheet and gives the focus back", &format!("!document.querySelector({AREA:?}) && document.activeElement === document.querySelector({OPEN:?})")).await?;
    open(a).await?;
    a.click("[data-testid=field-tint-done]").await?;
    a.wait_until("Done closes the sheet and gives the focus back", &format!("!document.querySelector({AREA:?}) && document.activeElement === document.querySelector({OPEN:?})")).await?;
    Ok("at 390 px the closed field is one row high, the open picker is a sheet over a dimmed page with 44 px targets, a finger picked #ff0000 and then #00ffff, the sheet has its title, a close button and a hex box of 44 px, a colour typed in the hex box set the field, the close button closed the sheet with the focus back on the colour square, and Done closed it".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.on_collection(COLLECTION, make, async |token| all_four(a, t, token).await)
        .await
}

/// Dragging, the keys, saving, and a finger at 390 px.
async fn all_four(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let one = dragging(a).await?;
    let two = keys(a).await?;
    let three = saving(a, t, token).await?;
    let four = a.at_phone(async || touching(a).await).await?;
    Ok(format!("{one}; {two}; {three}; {four}"))
}
