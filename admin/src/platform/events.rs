//! What an event hit: whether a click landed on a link, a button or a box inside the row that holds it, so that the row does not take
//! a click that belongs to what is inside it, and whether a key was pressed in a text box. A key a part of the page has handled can be
//! kept from the shortcuts of the page (they listen on the window, past the handlers of the page).

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use wasm_bindgen::JsCast;

/// What takes a click of its own.
const CONTROLS: &str = "a, button, input, select, textarea, label";

/// Is the target of the event a control (or inside one)?
fn in_control(event: &web_sys::Event) -> bool {
    event
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .and_then(|el| el.closest(CONTROLS).ok().flatten())
        .is_some()
}

/// Did the click land on a control (a link, a button, a box) inside the element that handles it?
pub fn on_control(e: &MouseEvent) -> bool {
    e.data()
        .try_as_web_event()
        .is_some_and(|event| in_control(&event))
}

/// The same for a button other than the main one (a middle click is a pointer event of its own).
pub fn on_control_pointer(e: &PointerEvent) -> bool {
    e.data()
        .try_as_web_event()
        .is_some_and(|event| in_control(&event))
}

/// Was the key pressed in a text box (not on a button or a checkbox next to it)?
pub fn in_text_box(e: &KeyboardEvent) -> bool {
    e.data()
        .try_as_web_event()
        .and_then(|event| event.target())
        .is_some_and(|t| {
            t.dyn_into::<web_sys::HtmlInputElement>()
                .is_ok_and(|i| i.type_() != "checkbox")
        })
}

/// Keep the key from the rest of the page, the shortcuts on the window too (Escape in a popover must not also close the panel
/// that holds it).
pub fn keep_key(e: &KeyboardEvent) {
    e.stop_propagation();
    if let Some(event) = e.data().try_as_web_event() {
        event.stop_propagation();
    }
}
