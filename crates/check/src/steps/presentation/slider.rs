//! Dragging a slider (issue #247), in the components gallery on the 0 to 10 slider that can be cleared: a drag that starts on the track
//! (off the thin rail, away from the thumb) moves the thumb, slowly with the mouse and quickly out of the track and past its end; while
//! dragged the thumb is under the pointer (between two steps) and the value snaps; let go, the thumb settles on the value. On a phone
//! (390 px, touch) a finger does the same without scrolling the page. Track and thumbs are 44 px targets with `touch-action: none`;
//! the number box sets an exact value, and the compact clear button empties it, both in the row of the track.
//!
//! A file of its own: the closest step, `pin` in `inputs.rs` (a gallery component used the way a person does), is in a file at
//! 280 lines, and this step would take it over 300.

use crate::driver::pointer::{Phase, Pointer};
use crate::driver::Admin;
use crate::steps::ui::a11y::SETTLED;
use serde::Deserialize;

crate::steps::auto_step!("slider-drag", 205, |c, r| {
    if let Some(admin) = c.admin {
        match run(admin, c.base).await {
            Ok(d) => r.record("slider-drag", true, d),
            Err(e) => r.record("slider-drag", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

const SLIDER: &str = "g-slider-steps";

/// Half the knob: the knob's middle runs from this far in from one end of the track to this far in from the other.
const HALF_KNOB: f64 = 12.0;

/// The point at fraction `f` of the knob's run on a track that starts at `left` and is `width` wide.
fn along(left: f64, width: f64, f: f64) -> f64 {
    left + HALF_KNOB + f * (width - 2.0 * HALF_KNOB)
}

/// The track (left edge, width, middle, height), each thumb (middle, width, height, value), the touch-action of track and thumb,
/// and the row: the middles of the track, the number box and the clear button, and the width of the clear button.
#[derive(Deserialize, Debug)]
struct Geom {
    x: f64,
    w: f64,
    y: f64,
    h: f64,
    thumbs: Vec<(f64, f64, f64, f64)>,
    touch: (String, String),
    row: Vec<f64>,
    clear: f64,
    heights: (f64, f64),
}

const GEOM: &str = "(() => { const s = document.querySelector('[data-testid=ID]'); const line = s.closest('.slider-line'); \
    const box = el => { const r = el.getBoundingClientRect(); return r; }; const t = box(s.querySelector('.sl-track')); \
    const thumbs = [...s.querySelectorAll('[role=slider]')].map(e => { const r = box(e); return [r.x + r.width / 2, r.width, r.height, +e.getAttribute('aria-valuenow')]; }); \
    const mid = el => { if (!el) return -1; const r = box(el); return r.y + r.height / 2; }; const clear = line.querySelector('[data-testid=ID-clear]'); \
    return { x: t.x, w: t.width, y: t.y + t.height / 2, h: t.height, thumbs, \
      touch: [getComputedStyle(s.querySelector('.sl-track')).touchAction, getComputedStyle(s.querySelector('[role=slider]')).touchAction], \
      row: [t.y + t.height / 2, mid(line.querySelector('[data-testid=ID-number]')), mid(clear)], clear: clear ? box(clear).width : -1, \
      heights: [box(line.querySelector('[data-testid=ID-number]').closest('.field-box') || line.querySelector('[data-testid=ID-number]')).height, clear ? box(clear).height : -1] }; })()";

async fn geom(a: &Admin) -> Result<Geom, String> {
    a.eval(&GEOM.replace("ID", SLIDER)).await
}

/// Open the gallery with the slider in the middle of the window.
async fn open(a: &Admin) -> Result<Geom, String> {
    a.goto("/admin/components").await?;
    a.wait(&format!("[data-testid={SLIDER}]")).await?;
    a.wait_until("the page to settle", SETTLED).await?;
    let js = format!("(document.querySelector('[data-testid={SLIDER}]').scrollIntoView({{ block: 'center', behavior: 'instant' }}), true)");
    a.eval::<bool>(&js).await?;
    a.frames(2).await?;
    geom(a).await
}

async fn value_is(a: &Admin, v: u32) -> Result<(), String> {
    let js = format!("document.querySelector('[data-testid={SLIDER}-thumb-0]').getAttribute('aria-valuenow') === '{v}'");
    a.wait_until(&format!("the slider to say {v}"), &js).await
}

/// The thumb is drawn at `x` (within 2 px).
async fn thumb_at(a: &Admin, x: f64, when: &str) -> Result<(), String> {
    a.frames(2).await?;
    let g = geom(a).await?;
    let at = g.thumbs.first().map_or(f64::NAN, |t| t.0);
    if (at - x).abs() > 2.0 {
        return Err(format!("{when}, the thumb is at {at:.1} px, not at {x:.1} px"));
    }
    Ok(())
}

/// Targets of 44 px, no touch gesture of the browser, and the number box and clear button in the row of the track, of one height.
fn check_parts(g: &Geom, widest_clear: f64) -> Result<(), String> {
    if g.h < 44.0 || g.thumbs.iter().any(|t| t.1 < 44.0 || t.2 < 44.0) {
        return Err(format!("the track ({:.0} px high) or a thumb ({:?}) is under 44 px", g.h, g.thumbs));
    }
    if g.touch != ("none".to_string(), "none".to_string()) {
        return Err(format!("touch-action of track and thumb is {:?}, not none", g.touch));
    }
    if g.row.iter().any(|m| (m - g.row[0]).abs() > 2.0) {
        return Err(format!("the track, the number box and the clear button are not in one row: middles {:?}", g.row));
    }
    if g.clear < 0.0 || g.clear > widest_clear {
        return Err(format!("the clear button is {:.0} px wide (compact is at most {widest_clear} px)", g.clear));
    }
    if (g.heights.0 - g.heights.1).abs() > 1.0 {
        return Err(format!("the number box ({:.0} px) and the clear button ({:.0} px) are not the same height", g.heights.0, g.heights.1));
    }
    Ok(())
}

/// Mouse: a slow drag from the track, a quick one from the thumb out of the track, the number box and the clear button.
async fn mouse(a: &Admin) -> Result<(), String> {
    let g = open(a).await?;
    check_parts(&g, 36.0)?;
    let x = |f: f64| along(g.x, g.w, f);
    // Off the rail (15 px under its middle) and away from the thumb: the drag must still take.
    let y = g.y + 15.0;
    a.pointer(Pointer::Mouse, Phase::Down, (x(0.8), y)).await?;
    value_is(a, 8).await?;
    for k in 1..=20 {
        let f = 0.8 + (0.43 - 0.8) * f64::from(k) / 20.0;
        a.pointer(Pointer::Mouse, Phase::Move, (x(f), y)).await?;
    }
    value_is(a, 4).await?;
    thumb_at(a, x(0.43), "during a slow mouse drag").await?;
    a.pointer(Pointer::Mouse, Phase::Up, (x(0.43), y)).await?;
    thumb_at(a, x(0.4), "after the mouse let go").await?;
    let from = geom(a).await?.thumbs.first().map_or(x(0.4), |t| t.0);
    a.pointer(Pointer::Mouse, Phase::Down, (from, g.y)).await?;
    a.pointer(Pointer::Mouse, Phase::Move, (x(0.7), g.y + 40.0)).await?;
    a.pointer(Pointer::Mouse, Phase::Move, (x(1.0) + 60.0, g.y + 80.0)).await?;
    value_is(a, 10).await?;
    thumb_at(a, x(1.0), "dragged past the end").await?;
    a.pointer(Pointer::Mouse, Phase::Up, (x(1.0) + 60.0, g.y + 80.0)).await?;
    exact_and_clear(a, g.x, g.w).await
}

/// The number box sets an exact value; the clear button empties the box and stays in its place, greyed out.
async fn exact_and_clear(a: &Admin, left: f64, width: f64) -> Result<(), String> {
    let number = format!("[data-testid={SLIDER}-number]");
    a.set_value(&number, "6").await?;
    value_is(a, 6).await?;
    thumb_at(a, along(left, width, 0.6), "after 6 was typed").await?;
    a.click(&format!("[data-testid={SLIDER}-clear]")).await?;
    let off = format!("document.querySelector('{number}').value === '' && document.querySelector('[data-testid={SLIDER}-clear]')?.disabled === true");
    a.wait_until("the number box to be empty and the clear button greyed out", &off).await
}

/// Touch, on a phone: a slow drag with one finger from the track moves the thumb under it and does not scroll the page.
async fn touch(base: &str) -> Result<(), String> {
    let a = Admin::open_sized(base, 390, 844, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        let g = open(&a).await?;
        check_parts(&g, 44.0)?;
        let x = |f: f64| along(g.x, g.w, f);
        let y = g.y + 12.0;
        let before: f64 = a.eval("scrollY").await?;
        a.pointer(Pointer::Touch, Phase::Down, (x(0.2), y)).await?;
        value_is(&a, 2).await?;
        for k in 1..=15 {
            let f = 0.2 + (0.67 - 0.2) * f64::from(k) / 15.0;
            a.pointer(Pointer::Touch, Phase::Move, (x(f), y)).await?;
        }
        value_is(&a, 7).await?;
        thumb_at(&a, x(0.67), "during a touch drag").await?;
        let after: f64 = a.eval("scrollY").await?;
        a.pointer(Pointer::Touch, Phase::Up, (x(0.67), y)).await?;
        thumb_at(&a, x(0.7), "after the finger let go").await?;
        if (after - before).abs() > 0.5 {
            return Err(format!("the touch drag scrolled the page from {before} to {after}"));
        }
        Ok(())
    }
    .await;
    a.close().await;
    result
}

async fn run(a: &Admin, base: &str) -> Result<String, String> {
    mouse(a).await.map_err(|e| format!("mouse, 1440 px: {e}"))?;
    touch(base).await.map_err(|e| format!("touch, 390 px: {e}"))?;
    Ok("on the 0 to 10 slider: a slow mouse drag from the track (15 px off the rail) and a quick one out of the track past its end \
        moved the thumb, which stayed under the pointer between steps (within 2 px) and settled on the snapped value when let go; \
        a finger did the same at 390 px without scrolling the page; track and thumb are 44 px with touch-action none; typing 6 set it; \
        the compact clear button, in the row of the track, emptied it"
        .into())
}
