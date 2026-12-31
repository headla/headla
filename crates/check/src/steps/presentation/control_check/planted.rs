//! The checks of the checks (issue #270): a control with a fault planted in its page has to fail, and for that fault. A step that goes
//! wrong on the way (a click, the typing, the reading) is an error of its own, never the proof.
//!
//! Not part of `judge_tests.rs`, the closest: that feeds the judgements made-up readings; this plants the fault in a real page, so what
//! the browser reads is proven too.

use super::feel::measured;
use super::invalid::typed_and_left;
use super::judge::{feel_within, kept_invalid, Fault, PAINT_BUDGET_MS};
use super::Field;
use crate::driver::Admin;
use crate::target::Target;
use headla::libs::core::presentation::controls;

/// The field of a control, on a blank form.
async fn field<'a>(a: &'a Admin, t: &'a Target, token: &'a str, control: &'static str) -> Result<Field<'a>, String> {
    let c = controls::rules_shared().get(control).ok_or(format!("the planted control: no {control} control"))?;
    let f = Field::new(a, t, token, control, c.script());
    f.open_new().await?;
    Ok(f)
}

/// The time control with its box made to drop what was typed when it is left: the invalid-input check has to say it was dropped.
pub async fn dropped(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let f = field(a, t, token, "time").await?;
    let plant = format!(
        "(() => {{ const el = document.querySelector({:?}); el.addEventListener('blur', () => {{ \
         Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, ''); }}); return true; }})()",
        f.sel(f.script.entry)
    );
    a.eval::<bool>(&plant).await?;
    let typed = *f.script.invalid.first().ok_or("the planted control: the time control has no invalid text")?;
    let seen = typed_and_left(&f, (f.script.entry, typed), false).await?;
    match kept_invalid(typed, &seen) {
        Err(Fault::Dropped(_)) => Ok(()),
        other => Err(format!("a planted time box that drops what was typed was not caught as dropped: {other:?} ({seen:?})")),
    }
}

/// How long a planted busy page takes for each event.
const BUSY_MS: f64 = PAINT_BUDGET_MS + 100.0;

/// Make the page busy for `BUSY_MS` on every event of this kind.
async fn busy_on(a: &Admin, event: &str) -> Result<(), String> {
    let plant = format!(
        "(window.addEventListener('{event}', () => {{ const end = performance.now() + {BUSY_MS}; while (performance.now() < end); }}), true)"
    );
    a.eval::<bool>(&plant).await.map(|_| ())
}

/// The text control with a page that is busy for longer than the budget on every letter: the feel check has to say the input is slow.
pub async fn slow_typing(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let f = field(a, t, token, "text").await?;
    busy_on(a, "input").await?;
    let m = measured(&f).await?;
    match feel_within(&m) {
        Err(e) if m.worst_ms > PAINT_BUDGET_MS && e.contains("an input took") => Ok(()),
        other => Err(format!("planted typing that takes {BUSY_MS} ms a letter was not caught: {other:?} ({m:?})")),
    }
}

/// The slider with a page that is busy for longer than the budget on every move: the feel check has to say the drag is slow.
pub async fn slow_drag(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    let f = field(a, t, token, "slider").await?;
    busy_on(a, "pointermove").await?;
    let m = measured(&f).await?;
    match feel_within(&m) {
        Err(e) if m.drag_ms.is_some_and(|ms| ms > PAINT_BUDGET_MS) && e.contains("drag") => Ok(()),
        other => Err(format!("a planted drag that takes {BUSY_MS} ms a move was not caught: {other:?} ({m:?})")),
    }
}
