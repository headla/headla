//! The browser's history: a new entry, a replaced entry, and a callback for back and forward. Outside the browser (unit tests)
//! there is no history to change.

use wasm_bindgen::prelude::*;

/// Add a history entry for `path` (the address changes, the page does not reload).
pub fn push(path: &str) {
    if let Some(h) = history() {
        let _ = h.push_state_with_url(&JsValue::NULL, "", Some(path));
    }
}

/// Change the current entry to `path`.
pub fn replace(path: &str) {
    if let Some(h) = history() {
        let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(path));
    }
}

/// The page's history; none outside the browser (a unit test that goes to another page changes only the route it keeps).
#[cfg(target_arch = "wasm32")]
fn history() -> Option<web_sys::History> {
    web_sys::window().and_then(|w| w.history().ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn history() -> Option<web_sys::History> {
    None
}

/// Call `f` whenever the person goes back or forward (for as long as the page lives).
pub fn on_pop(f: impl FnMut() + 'static) {
    let cb = Closure::<dyn FnMut()>::new(f);
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("popstate", cb.as_ref().unchecked_ref());
    }
    cb.forget();
}
