//! Marking a field of a form as invalid for assistive technology, and moving the keyboard focus to it (issue #256). The control of a field
//! draws its own box, so the form finds the box by the `data-testid` of the field (`field-title`): the box itself when it takes input, else the first
//! one inside it.

use wasm_bindgen::JsCast;

/// What takes input inside a field.
const CONTROLS: &str = "input, select, textarea, button, [contenteditable=true], [tabindex]";

/// The element of the field `testid` that takes input.
fn control(testid: &str) -> Option<web_sys::HtmlElement> {
    let doc = web_sys::window()?.document()?;
    let found = doc
        .query_selector(&format!("[data-testid=\"{testid}\"]"))
        .ok()??;
    let takes = found.matches(CONTROLS).unwrap_or(false);
    let inner = if takes {
        found
    } else {
        found.query_selector(CONTROLS).ok().flatten()?
    };
    inner.dyn_into::<web_sys::HtmlElement>().ok()
}

/// The field `testid` is invalid: its box says so (`aria-invalid`) and points at the message `message_id` (`aria-describedby`).
pub fn mark(testid: &str, message_id: &str) {
    if let Some(el) = control(testid) {
        let _ = el.set_attribute("aria-invalid", "true");
        let _ = el.set_attribute("aria-describedby", message_id);
    }
}

/// The field `testid` is not invalid (any more).
pub fn clear(testid: &str) {
    if let Some(el) = control(testid) {
        let _ = el.remove_attribute("aria-invalid");
        let _ = el.remove_attribute("aria-describedby");
    }
}

/// Move the keyboard focus to the box of the field `testid`, and bring it into view.
pub fn focus(testid: &str) {
    if let Some(el) = control(testid) {
        let _ = el.focus();
        let opts = web_sys::ScrollIntoViewOptions::new();
        opts.set_block(web_sys::ScrollLogicalPosition::Nearest);
        el.scroll_into_view_with_scroll_into_view_options(&opts);
    }
}
