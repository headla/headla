//! What the window is like: its width, and a listener for when it changes.

use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// The window's inner width in pixels (1280 when it can't be read).
pub fn window_width() -> u32 {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .map(|w| w as u32)
        .unwrap_or(1280)
}

type Handler = Closure<dyn FnMut()>;

/// A listener for the window's `resize` (a drag of its edge, a phone turned round). [`WidthListener::remove`] takes it away.
pub struct WidthListener {
    closure: Handler,
}

impl std::fmt::Debug for WidthListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WidthListener").finish_non_exhaustive()
    }
}

impl WidthListener {
    /// Stop listening.
    pub fn remove(self) {
        if let Some(window) = web_sys::window() {
            let _ = window.remove_event_listener_with_callback(
                "resize",
                self.closure.as_ref().unchecked_ref(),
            );
        }
    }
}

/// Call `f` with the new width each time the window is resized. None when there is no window.
pub fn on_width(mut f: impl FnMut(u32) + 'static) -> Option<WidthListener> {
    let closure: Handler = Closure::new(move || f(window_width()));
    let window = web_sys::window()?;
    window
        .add_event_listener_with_callback("resize", closure.as_ref().unchecked_ref())
        .ok()?;
    Some(WidthListener { closure })
}

/// Whether the window is at least `min` px wide, in a signal that follows the window while the component that calls this is on the page.
/// The signal is set only when the answer changes, so dragging a window edge redraws nothing until `min` is crossed.
pub fn use_min_width(min: u32) -> dioxus::prelude::Signal<bool> {
    use dioxus::prelude::*;
    let mut wide = use_signal(move || window_width() >= min);
    let listener = use_hook(move || {
        Rc::new(RefCell::new(on_width(move |w| {
            let now = w >= min;
            if *wide.peek() != now {
                wide.set(now);
            }
        })))
    });
    use_drop(move || {
        if let Some(l) = listener.borrow_mut().take() {
            l.remove();
        }
    });
    wide
}
