//! Keyboard only: from the element just before the control, Tab reaches the control, its keyboard acts put a value in, Tab leaves it,
//! it shows that value, and a saved item holds it. No mouse is used once the form is open. A scale also takes keys on its thumb itself
//! (`[role=slider]`, not only in its number box): End goes to the end, Arrow Down one step back, and the value the thumb says is the
//! one the number box shows and the API holds (issue #1244).

use super::judge::shown_and_stored;
use super::{Check, Field, Outcome};
use headla::libs::core::registry::Entry;

pub struct Keyboard;

pub static ENTRY: Keyboard = Keyboard;

impl Entry for Keyboard {
    fn id(&self) -> &'static str {
        "keyboard"
    }

    fn order(&self) -> u16 {
        60
    }
}

/// Put the focus on what comes just before the field in the order of Tab; true when there is such an element.
const BEFORE: &str = "(w => { const all = [...document.querySelectorAll('a[href], button, input, textarea, select, [tabindex], [contenteditable=true]')] \
    .filter(e => !e.disabled && e.tabIndex >= 0 && e.offsetParent); const i = all.findIndex(e => w.contains(e)); \
    if (i < 1) return false; all[i - 1].focus(); return document.activeElement === all[i - 1]; })";

/// Tab on, inside the field, to its box (past a toolbar or tabs before it), as a person at the keyboard does.
async fn to_entry(f: &Field<'_>) -> Result<(), String> {
    let at = format!("document.querySelector({:?})?.contains(document.activeElement) ?? false", f.sel(f.script.entry));
    for _ in 0..30 {
        if f.a.eval::<bool>(&at).await? {
            return Ok(());
        }
        f.a.press("Tab").await?;
    }
    Err(format!("Tab does not reach the box of the control (the focus is on {})", f.focus().await))
}

/// The keys of the thumb of a scale: with the focus on `[role=slider]`, End and Arrow Down move it, and it, the number box and the saved
/// item say the same number. Nothing happens for a control that is no scale.
async fn thumb(f: &Field<'_>) -> Result<String, String> {
    if !f.script.range {
        return Ok(String::new());
    }
    f.open_new().await?;
    let w = f.wrapper();
    let slider = format!("document.querySelector({w:?} + ' [role=slider]')");
    let focus = format!("(s => {{ if (!s) return false; s.focus(); return document.activeElement === s; }})({slider})");
    if !f.a.eval::<bool>(&focus).await? {
        return Err("the thumb ([role=slider]) cannot take the focus".into());
    }
    f.a.press("End").await?;
    f.a.settled().await?;
    let (end, at_end) = (f.a.eval::<f64>(&format!("+{slider}.getAttribute('aria-valuemax')")).await?, super::drag::value(f.a, &w).await?);
    if (end - at_end).abs() > 1e-9 {
        return Err(format!("End on the thumb gives {at_end}, not the end of the scale {end}"));
    }
    f.a.press("ArrowDown").await?;
    f.a.settled().await?;
    let now = super::drag::value(f.a, &w).await?;
    if now >= end {
        return Err(format!("Arrow Down on the thumb leaves the value at {now} (the end is {end})"));
    }
    let shown = f.seen(f.script.entry).await?.held;
    if shown.trim().replace(',', ".").parse::<f64>().ok().is_none_or(|s| (s - now).abs() > 1e-9) {
        return Err(format!("the thumb says {now}, the number box shows {shown:?}"));
    }
    let held = f.saved(&format!("keyboard thumb {}", f.control)).await?;
    if held.as_f64().is_none_or(|h| (h - now).abs() > 1e-9) {
        return Err(format!("the thumb says {now}, but the API holds {held}"));
    }
    Ok(format!("; on the thumb End gives {end} and Arrow Down {now}, saved as {held}"))
}

impl Check for Keyboard {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let w = f.wrapper();
            if !f.a.eval::<bool>(&format!("({BEFORE})(document.querySelector({w:?}))")).await? {
                let inside = f.a.eval::<String>(&format!("document.querySelector({w:?}).innerHTML.slice(0, 300)")).await?;
                return Err(format!("nothing before the field takes the focus (the field holds {inside})"));
            }
            f.a.press("Tab").await?;
            let inside = format!("document.querySelector({w:?}).contains(document.activeElement)");
            if !f.a.eval::<bool>(&inside).await? {
                return Err("Tab from the element before it does not reach the control".into());
            }
            if !f.script.entry.is_empty() {
                to_entry(f).await?;
            }
            let mut trail = vec![f.focus().await];
            for act in f.script.keys.acts {
                f.act(act, false).await?;
                // A person looks before the next key: what the key opened or loaded is there.
                f.a.settled().await?;
                trail.push(f.focus().await);
            }
            f.a.press("Tab").await?;
            let keys = f.script.keys;
            f.shows(keys.shown, "after the keyboard alone").await.map_err(|e| format!("{e} (the focus went {})", trail.join(" > ")))?;
            let shown = f.shown().await?;
            let held = f.saved(&format!("keyboard {}", f.control)).await?;
            if !shown_and_stored(&keys, &shown, &held) {
                return Err(format!("it shows {shown:?} after the keyboard alone, but the API holds {held}, not {}", keys.stored));
            }
            let thumb = thumb(f).await?;
            Ok(format!("Tab reaches it; the keyboard alone puts in {shown:?}, saved as {held}{thumb}"))
        })
    }
}
