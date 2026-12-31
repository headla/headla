//! Names: with the first value in, every part of the control a person can press or type in has a name for a screen reader, and a button
//! that shows only an icon says the name as its tooltip too: the one tooltip layer (`components/overlays/icon_tips.rs`, issue #511) shows
//! the `aria-label` of such a button, so the label must be on the button itself, with no native `title` beside it; an empty text area
//! says what to write in it.
//!
//! The closest check is `targets.rs`, which measures the same parts on a phone; a tooltip is for a mouse, so this one runs in the desktop
//! browser.

use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct Names;

pub static ENTRY: Names = Names;

impl Entry for Names {
    fn id(&self) -> &'static str {
        "names"
    }

    fn order(&self) -> u16 {
        65
    }
}

/// The parts with no name, and the icon buttons with no tooltip, as text.
const NAMELESS: &str = "(w => { const said = e => (e.getAttribute('aria-label') || (e.getAttribute('aria-labelledby') || '').split(/\\s+/) \
      .map(id => id && document.getElementById(id)?.innerText || '').join(' ') || [...(e.labels || [])].map(l => l.innerText).join(' ') || '').trim(); \
    const out = []; for (const e of w.querySelectorAll('button, input, textarea, select, [role=slider], [role=switch], [role=combobox], [contenteditable=true]')) { \
      if (!e.offsetParent || e.closest('[aria-hidden=true]')) continue; \
      const words = (e.matches('button') ? e.innerText : '').trim(), name = said(e) || words || (e.title || '').trim(), id = e.dataset.testid || e.className || e.tagName; \
      if (!name) out.push(id + ' has no name'); \
      else if (e.matches('button.icon-btn, button.icon-tip') && !words) { \
        if (!(e.getAttribute('aria-label') || '').trim()) out.push(id + ' has no tooltip'); \
        else if (e.title || e.closest('[title]')) out.push(id + ' has a second tooltip'); } } \
    return out; })";

/// The empty text areas with no hint of what to write (code has its line numbers and its status under it).
const NO_HINT: &str = "(w => [...w.querySelectorAll('textarea:not(.code-area)')].filter(e => e.offsetParent && !e.value && !e.placeholder.trim()).map(e => (e.dataset.testid || 'a text area') + ' has no hint'))";

impl Check for Names {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let on_field = |js: &str| format!("({js})(document.querySelector({:?}))", f.wrapper());
            let mut wrong: Vec<String> = f.a.eval(&on_field(NO_HINT)).await?;
            f.put_first().await?;
            wrong.extend(f.a.eval::<Vec<String>>(&on_field(NAMELESS)).await?);
            if wrong.is_empty() {
                Ok("every part has a name, every icon button a tooltip, and an empty text area says what to write".into())
            } else {
                Err(wrong.join(", "))
            }
        })
    }
}
