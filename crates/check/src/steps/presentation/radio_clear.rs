//! The clear control of an optional radio choice (issue #261): a radio group of an optional field has a button that clears the
//! choice, the button is at the end of the choices in their row, the choice is gone from the form and the saved item holds no choice. The closest
//! test is `control-dropdown` in `controls.rs`, which clears a dropdown; it cannot be extended, because a radio group is another control
//! with its own clear button, and this step makes its own optional field the way `control-rich-text` makes its field. A file of its
//! own keeps `controls.rs` under 300 lines.

use super::controls::{article, axe_clean, remove};
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("control-radio-clear", 372, |c, r| {
    if let Some(admin) = c.admin {
        match clear_radio(admin, c.target).await {
            Ok(d) => r.record("control-radio-clear", true, d),
            Err(e) => {
                let page = match admin.console_errors().first() {
                    Some(first) => format!("; the page reported: {first}"),
                    None => String::new(),
                };
                r.record("control-radio-clear", false, format!("{e}{page}"));
            }
        }
    }
});

/// The choice is cleared when no radio is chosen and the clear button is gone.
const CLEARED: &str = "!document.querySelector('[data-testid=field-mood-clear]') && \
    [...document.querySelectorAll('[data-testid^=field-mood-][role=radio]')].every(r => r.getAttribute('aria-checked') === 'false')";

/// The clear button is at the end of the choices, in their row: it is right of the last choice and centred on the row's line.
const ALIGNED: &str = "(() => { const b = document.querySelector('[data-testid=field-mood-clear]'); \
    const rs = [...document.querySelectorAll('[data-testid^=field-mood-][role=radio]')]; const last = rs[rs.length - 1]; \
    if (!b || !last) return false; const br = b.getBoundingClientRect(), lr = last.getBoundingClientRect(); \
    return br.left >= lr.right && Math.abs((br.top + br.height / 2) - (lr.top + lr.height / 2)) <= 4; })()";

/// Short choices flow in one row (a column each), at any width: every radio of the group has the same top edge.
const ONE_ROW: &str = "(() => { const tops = new Set([...document.querySelectorAll('[data-testid^=field-mood-][role=radio]')].map(r => Math.round(r.getBoundingClientRect().top))); \
    return tops.size === 1 ? '' : 'the choices stack in ' + tops.size + ' rows at ' + innerWidth + ' px'; })()";

/// The fields side by side in a row of the item form start their first boxes on one line (review of #431: a field with a help text beside
/// one without it). Issue #763: the room of the missing help text stands above the label, so the labels of the row may differ and no
/// label stands apart from its box.  A switch is a control like a box (issue #763). Fields share a row when their tops are equal and they stand in the same area (the writing column and the details rail of issue #495 are two areas, not one row).
const LABELS: &str = "(() => { const R = e => e.getBoundingClientRect(); const cells = [...document.querySelectorAll('.item-fields > *')]; \
    for (const c of cells) for (const d of cells) { if (c === d || c.parentElement !== d.parentElement || Math.abs(R(c).top - R(d).top) > 1 || R(c).left >= R(d).left) continue; \
        const bc = c.querySelector(':scope > .field > :not(.label, .description)'), bd = d.querySelector(':scope > .field > :not(.label, .description)'); if (!bc || !bd) continue; \
        if (Math.abs(R(bc).top - R(bd).top) > 1) return 'the boxes of ' + c.querySelector('.label')?.innerText + ' and ' + d.querySelector('.label')?.innerText + ' of one row are ' + Math.round(R(bd).top - R(bc).top) + ' px apart'; } \
    return ''; })()";

/// Decision (#1324, rest of #1169): beside radios the button keeps this common height, and is taller than the 20 px radios; that is no fault.
/// The review of #546: the clear button is as tall as the form's other small buttons (Now and Clear of a date: the common 36 px since #1040, the height of a text box,
/// issue #495, a text box on a phone), the Mood field has a hint under its choices, and the mark of the changed field is a word inside the field's column, no taller
/// than a line of text.
const LOOK: &str = "(() => { const R = e => e.getBoundingClientRect(); const b = document.querySelector('[data-testid=field-mood-clear]'), box = document.querySelector('[data-testid=field-title]'), out = []; \
    const want = box && R(box).height; if (b && box && Math.abs(R(b).height - want) > 1) out.push(`the clear button is ${R(b).height} px, want ${want} px (a text box is ${R(box).height} px)`); \
    const f = document.querySelector('[data-testid=field-box-mood]'); if (!f?.querySelector('.description')?.innerText.trim()) out.push('Mood has no hint under its choices'); \
    const m = f?.querySelector('.field-changed-note'); if (!m || !m.innerText.trim()) out.push('the changed Mood field has no worded mark'); \
    else { if (R(m).left < R(f).left - 0.5 || R(m).right > R(f).right + 0.5) out.push('the changed mark is outside the field column'); if (R(m).height > 24) out.push(`the changed mark is ${R(m).height} px tall`); \
        const l = f.querySelector('.label'); if (l && Math.abs((R(m).top + R(m).height / 2) - (R(l).top + R(l).height / 2)) > 4) out.push('the changed mark is not on the line of the label of Mood'); } \
    return out.join('; '); })()";

/// Make an optional radio field, clear a chosen radio in the item form, save, and remove the field again.
async fn clear_radio(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin().await;
    t.add_article_field(token.as_deref(), json!({"field": "mood", "type": "string", "meta": {"control": "radio", "options": {"choices": ["draft", "live"]}}}))
        .await?;
    let result = in_form(a, t).await;
    t.call(Request::new("DELETE", "/fields/articles/mood").token(token.as_deref())).await;
    result
}

async fn in_form(a: &Admin, t: &Target) -> Result<String, String> {
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-mood-live]").await?;
    a.click("[data-testid=field-mood-live]").await?;
    a.wait("[data-testid=field-mood-clear]").await?;
    if !a.eval::<bool>(ALIGNED).await? {
        return Err("the clear button is not at the end of the choices, in their row".into());
    }
    pictures(a, "radio-clear").await?;
    axe_clean(a, "the item form with an optional radio choice").await?;
    a.click("[data-testid=field-mood-clear]").await?;
    a.wait_until("the choice is cleared", CLEARED).await?;
    a.type_into("[data-testid=field-title]", "Radio").await?;
    a.set_value("[data-testid=field-slug]", "self-test-radio").await?;
    a.click("[data-testid=save]").await?;
    let saved = article(t, "self-test-radio").await?;
    let stored = saved["mood"].clone();
    remove(t, &saved).await;
    // No choice is null, never "" (not one of the choices, and a filter for no value would miss it).
    if !stored.is_null() {
        return Err(format!("the saved item holds {stored} for no choice; it needs null"));
    }
    Ok("an optional radio choice has a clear button at the end of its row of choices; clicking it chooses nothing, and the saved item holds no choice".into())
}

/// The form with the choice made and its clear button, measured at a wide window and at a phone width (the choices in one row, the
/// labels of a row on one line); the window is restored after.
/// A picture of each is taken only when the run names a folder for them (`HEADLA_CHECK_SHOTS`).
async fn pictures(a: &Admin, name: &str) -> Result<(), String> {
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.eval::<bool>("(() => { document.querySelector('[data-testid=field-mood-clear]')?.scrollIntoView({ block: 'center' }); return true; })()").await?;
        let mut fault: String = a.eval(ONE_ROW).await?;
        if fault.is_empty() {
            fault = a.eval(LABELS).await?;
        }
        if fault.is_empty() {
            fault = a.eval(LOOK).await?;
        }
        let dot: f64 = a.eval("document.querySelector('[data-testid^=field-mood-][role=radio] .rd-dot')?.getBoundingClientRect().width ?? 0").await?;
        let fault = if fault.is_empty() && dot.round() != 20.0 { format!("the radio circle is {dot} px; the checkboxes are 20 px") } else { fault };
        if !fault.is_empty() {
            return Err(fault);
        }
        if let Some(path) = crate::env::review_shot(&format!("{name}-{width}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1280, 800).await
}
