//! The feel: while the first value is put in the browser measures the time from each press to the next paint (Event Timing) and the layout
//! shift. Event Timing says nothing of a fast input and leaves out the moves of a pointer, so the page itself times each letter typed and,
//! on a scale, each move of a drag, from the event to just after the next frame. All stay within their budgets, and a control that is typed
//! in or dragged with nothing measured fails.

use super::drag::{declared, stroke};
use super::judge::{feel_within, Feel as Measured};
use super::{Check, Field, Outcome};
use crate::driver::pointer::Pointer;
use headla::libs::core::registry::Entry;

pub struct Feel;

pub static ENTRY: Feel = Feel;

impl Entry for Feel {
    fn id(&self) -> &'static str {
        "feel"
    }

    fn order(&self) -> u16 {
        100
    }
}

/// Start measuring: every input that took 16 ms or more to paint, every layout shift, and every letter and every move of the
/// pointer (heard before the control hears it, so the work of the control counts) until the frame after it is drawn.
const WATCH: &str = "(() => { const f = window.__feel = { worst: 0, shift: 0, inputs: 0, moves: 0, drag: 0 }; \
    new PerformanceObserver(l => { for (const e of l.getEntries()) f.worst = Math.max(f.worst, e.duration); }) \
      .observe({ type: 'event', durationThreshold: 16 }); \
    new PerformanceObserver(l => { for (const e of l.getEntries()) f.shift += e.value; }).observe({ type: 'layout-shift' }); \
    const drawn = then => { const at = performance.now(); requestAnimationFrame(() => setTimeout(() => then(performance.now() - at))); }; \
    window.addEventListener('beforeinput', () => drawn(ms => { f.inputs += 1; f.worst = Math.max(f.worst, ms); }), true); \
    window.addEventListener('pointermove', e => { if (e.buttons) drawn(ms => { f.moves += 1; f.drag = Math.max(f.drag, ms); }); }, true); \
    return true; })()";

/// What was measured, once the last paint is in.
const READ: &str = "new Promise(done => requestAnimationFrame(() => setTimeout(() => { const f = window.__feel; \
    done({ worst_ms: f.worst, inputs: f.inputs, shift: f.shift, drag_ms: f.moves ? f.drag : null }); }, 300)))";

/// Put the first value in and, on a scale, drag the thumb: what the browser measured meanwhile.
pub async fn measured(f: &Field<'_>) -> Result<Measured, String> {
    f.a.eval::<bool>(WATCH).await?;
    if !f.script.entry.is_empty() {
        f.a.click(&f.sel(f.script.entry)).await?;
    }
    f.acts(f.script.first.acts, false).await?;
    let scale = declared(f).await?;
    if let Some(r) = &scale {
        stroke(f.a, &f.wrapper(), Pointer::Mouse, (r.thumb, r.y), 0.6).await?;
    }
    let m: Measured = f.a.eval(READ).await?;
    if m.inputs == 0 && !f.script.typed_text().is_empty() {
        return Err("text was typed, but no input was measured".into());
    }
    if scale.is_some() && m.drag_ms.is_none() {
        return Err("the thumb was dragged, but no move of the pointer was measured".into());
    }
    Ok(m)
}

impl Check for Feel {
    fn alone(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let m = measured(f).await?;
            feel_within(&m)?;
            let drag = m.drag_ms.map_or(String::new(), |ms| format!(", slowest move of a drag {ms:.0} ms"));
            Ok(format!("slowest input to paint {:.0} ms{drag}, layout shift {:.3}", m.worst_ms, m.shift))
        })
    }
}
