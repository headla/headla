//! Target size on a phone (390 px): every part of the control a finger can press (a button, a box, a thumb, a switch, a choice) is at
//! least 44 px high and wide, with the first value in (so the parts that only show with a value are measured too).

use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct Targets;

pub static ENTRY: Targets = Targets;

impl Entry for Targets {
    fn id(&self) -> &'static str {
        "targets"
    }

    fn order(&self) -> u16 {
        120
    }
}

/// The parts under 44 px, as text (`what width×height`).
const SMALL: &str = "(w => [...w.querySelectorAll('button, input, textarea, select, a[href], [role=slider], [role=switch], [role=radio], [role=checkbox], [role=combobox], [contenteditable=true]')] \
    .filter(e => e.offsetParent && !e.disabled && getComputedStyle(e).visibility !== 'hidden') \
    .map(e => [e, e.getBoundingClientRect()]).filter(([, r]) => r.width > 0 && (r.width < 44 || r.height < 44)) \
    .map(([e, r]) => (e.dataset.testid || e.getAttribute('aria-label') || e.tagName.toLowerCase()) + ' ' + Math.round(r.width) + '×' + Math.round(r.height)))";

impl Check for Targets {
    fn phone(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            f.put_first().await?;
            let small: Vec<String> = f.a.eval(&format!("({SMALL})(document.querySelector({:?}))", f.wrapper())).await?;
            if small.is_empty() {
                Ok("every part a finger presses is at least 44 px".into())
            } else {
                Err(format!("under 44 px at 390 px: {}", small.join(", ")))
            }
        })
    }
}
