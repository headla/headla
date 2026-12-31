//! How sliders sit in their rows (issue #247, screenshot review), measured in the components gallery at 1440 and at 390 px: each
//! row is as tall as an input (its number box starts at the row's top); the rail starts at the left edge of the label; the tracks
//! of single sliders of one kind (with a clear button or without) are of one length and every number box of one width; every row
//! ends at the row's right edge (with its clear button, its number box when it cannot be cleared, or the high box of a range);
//! labels keep to one line; the rail is drawn in the border grey of an input, and a disabled fill in a tint of its own; the lowest
//! and highest values are written under the track. A cleared slider shows a hollow knob of another look, its lowest and highest
//! values as the hint in its empty box and its clear button greyed out in its place, and its track and box stay where they were.
//! The window itself never scrolls (only the page area does), the invalid examples say what is wrong, and on a phone the buttons
//! of a form's toolbar have even gaps.
//!
//! A file of its own: the closest step, `slider-drag` in `slider.rs` (the same gallery slider, dragged), is at 200 lines, and
//! these measurements would take it over 300.

use crate::driver::Admin;
use crate::steps::ui::a11y::SETTLED;

crate::steps::auto_step!("slider-layout", 206, |c, r| {
    if let Some(admin) = c.admin {
        match run(admin, c.base).await {
            Ok(d) => r.record("slider-layout", true, d),
            Err(e) => r.record("slider-layout", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// The faults of the slider rows in the gallery, as sentences (none: an empty list).
const ROWS: &str = r#"(() => {
  const out = [], near = (a, b) => Math.abs(a - b) <= 1, box = e => e.getBoundingClientRect();
  const sec = document.querySelector('[data-testid=gallery-sliders]');
  const lines = [...sec.querySelectorAll('.slider-line')];
  const rails = { slot: [], bare: [] }, boxes = [], fills = [], rest = [];
  for (const l of lines) {
    const L = box(l), rail = box(l.querySelector('.sl-rail')), nums = [...l.querySelectorAll('.number-box')].map(box);
    const name = l.querySelector('[data-testid]').dataset.testid;
    if (!near(rail.left, L.left)) out.push(`${name}: the rail starts ${(rail.left - L.left).toFixed(0)} px from the row's left edge`);
    if (nums.some(n => !near(n.top, L.top))) out.push(`${name}: a number box starts ${(nums[0].top - L.top).toFixed(0)} px below the row's top`);
    nums.forEach(n => boxes.push(n.width));
    const range = l.classList.contains('range'), clear = l.querySelector('.sl-clear');
    if (!range) rails[clear ? 'slot' : 'bare'].push(rail.width);
    const last = clear ? box(clear) : nums[nums.length - 1];
    if (!near(last.right, L.right)) out.push(`${name}: the row ends ${(L.right - last.right).toFixed(0)} px before its right edge`);
    const fill = l.querySelector('.sl-fill');
    if (fill) (l.querySelector('.slider.disabled') ? fills : rest).push(getComputedStyle(fill).backgroundColor);
    if (!l.querySelector('.slider.disabled')) rest.push(getComputedStyle(l.querySelector('.sl-rail')).backgroundColor);
    const field = l.querySelector('.field-box') || l.querySelector('.number-box');
    if (!l.querySelector('.slider.disabled') && getComputedStyle(l.querySelector('.sl-rail')).backgroundColor !== getComputedStyle(field).borderTopColor) out.push(`${name}: the rail is not the border grey of an input`);
    const scale = l.querySelector('.sl-scale');
    if (!scale || scale.innerText.trim().split(/\s+/).length !== 2) out.push(`${name}: no lowest and highest value under the track`);
  }
  const spread = xs => Math.max(...xs) - Math.min(...xs);
  for (const [kind, ws] of Object.entries(rails)) if (ws.length && spread(ws) > 1) out.push(`the tracks of single sliders (${kind}) are ${ws.map(w => w.toFixed(0)).join(', ')} px long`);
  for (const f of fills) if (rest.includes(f)) out.push(`a disabled fill has the colour of an enabled fill or rail (${f})`);
  if (spread(boxes) > 1) out.push(`the number boxes are ${boxes.map(w => w.toFixed(0)).join(', ')} px wide`);
  for (const d of sec.querySelectorAll('.demo-label')) {
    if (box(d).height > 1.6 * parseFloat(getComputedStyle(d).lineHeight)) out.push(`the label "${d.innerText}" takes two lines`);
  }
  if (scrollY !== 0 || document.documentElement.scrollHeight > innerHeight + 1) out.push(`the window scrolls (${document.documentElement.scrollHeight} px high)`);
  for (const id of ['g-number-invalid', 'g-color-invalid', 'g-password-invalid', 'g-pin-invalid', 'g-textarea-invalid']) {
    const err = document.querySelector(`[data-testid=${id}]`)?.closest('.demo')?.querySelector('.field-error');
    if (!err || !err.innerText.trim()) out.push(`${id} shows no message that says what is wrong`);
  }
  return out;
})()"#;

/// Where the 0 to 10 slider's rail and number box are, its knob's border style and colour, and the box's value and hint.
const LOOK: &str = "(() => { const l = document.querySelector('[data-testid=g-slider-steps]').closest('.slider-line'); \
    const r = l.querySelector('.sl-rail').getBoundingClientRect(), n = l.querySelector('.number-box').getBoundingClientRect(); \
    const k = getComputedStyle(l.querySelector('.sl-thumb'), '::before'), i = l.querySelector('input'), c = l.querySelector('.sl-clear'); \
    return [r.left, r.width, n.left, k.borderTopStyle + ' ' + k.borderTopColor, i.value, i.placeholder, c ? (c.disabled ? 'off' : 'on') : 'none']; })()";

type Look = (f64, f64, f64, String, String, String, String);

/// Open the gallery with the sliders at the top of the page area, as a person scrolls to them, and check the rows.
async fn rows(a: &Admin) -> Result<(), String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery-sliders]").await?;
    a.wait_until("the page to settle", SETTLED).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=gallery-sliders]').scrollIntoView({ block: 'start' }), true)").await?;
    a.frames(2).await?;
    let faults: Vec<String> = a.eval(ROWS).await?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("; "))
    }
}

/// Clear the 0 to 10 slider: its knob looks different, its box shows "0–10" as its hint, its clear button stays in place greyed
/// out, and its track and box stay where they were.
async fn cleared(a: &Admin) -> Result<(), String> {
    a.set_value("[data-testid=g-slider-steps-number]", "3").await?;
    a.wait("[data-testid=g-slider-steps-clear]").await?;
    let set: Look = a.eval(LOOK).await?;
    a.click("[data-testid=g-slider-steps-clear]").await?;
    a.wait_until("the box to be empty", "document.querySelector('[data-testid=g-slider-steps-number]').value === ''").await?;
    a.frames(2).await?;
    let unset: Look = a.eval(LOOK).await?;
    if set.3 == unset.3 {
        return Err(format!("the knob with no value looks like one with a value ({})", unset.3));
    }
    if unset.5 != "0–10" {
        return Err(format!("the empty number box shows the hint {:?}, not its lowest and highest values", unset.5));
    }
    if (set.6.as_str(), unset.6.as_str()) != ("on", "off") {
        return Err(format!("the clear button is {} with a value and {} without one (want on, then off)", set.6, unset.6));
    }
    let moved = (set.0 - unset.0).abs().max((set.1 - unset.1).abs()).max((set.2 - unset.2).abs());
    if moved > 1.0 {
        return Err(format!("clearing moved the track or the box by {moved:.0} px"));
    }
    Ok(())
}

/// The gaps between the buttons of an article's toolbar on a phone (in one line) are even. The buttons are read in the order they show
/// (left to right), not in the order of the markup: the Discard button is first in the markup and last on the row.
async fn toolbar(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles").await?;
    a.click("[data-testid=item-row]").await?;
    a.wait("[data-testid=save]").await?;
    a.wait_until("the page to settle", SETTLED).await?;
    let gaps: Vec<f64> = a
        .eval("(() => { const bs = [...document.querySelector('.page-head.sticky .page-actions').children].map(e => e.getBoundingClientRect()).filter(r => r.width > 0).sort((a, b) => a.left - b.left); \
            const out = []; for (let i = 1; i < bs.length; i++) if (Math.abs(bs[i].top - bs[i - 1].top) < 2) out.push(bs[i].left - bs[i - 1].right); return out; })()")
        .await?;
    let (lo, hi) = gaps.iter().fold((f64::MAX, f64::MIN), |(l, h), g| (l.min(*g), h.max(*g)));
    if !gaps.is_empty() && hi - lo > 1.0 {
        return Err(format!("the gaps between the toolbar buttons are {gaps:?} px"));
    }
    Ok(())
}

async fn phone(base: &str) -> Result<(), String> {
    let a = Admin::open_sized(base, 390, 844, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        rows(&a).await?;
        toolbar(&a).await
    }
    .await;
    a.close().await;
    result
}

async fn run(a: &Admin, base: &str) -> Result<String, String> {
    rows(a).await.map_err(|e| format!("1440 px: {e}"))?;
    cleared(a).await.map_err(|e| format!("1440 px, cleared: {e}"))?;
    phone(base).await.map_err(|e| format!("390 px: {e}"))?;
    Ok("at 1440 and 390 px every slider row is as tall as an input, its rail starts at the label's edge, single tracks of one kind \
        are of one length and number boxes of one width, every row ends at its right edge, labels keep to one line, the rail is the \
        input border grey and a disabled fill has a tint of its own, the lowest and highest values are written under it, the window \
        does not scroll and each invalid example says what is wrong; a cleared slider has a hollow knob, 0–10 as the hint in its box \
        and a greyed clear button, and nothing moved; on a phone the toolbar buttons have even gaps"
        .into())
}
