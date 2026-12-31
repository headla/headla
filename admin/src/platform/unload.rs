//! The browser's own question when a tab is closed or reloaded while the page holds changes that are not saved (the `beforeunload`
//! event). The browser words the question itself; the page can only ask for it.

use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

type Handler = Closure<dyn FnMut(web_sys::Event)>;

thread_local! {
    static LISTENER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// Ask the browser to ask before the page goes away (`on`), or stop asking. Asking twice changes nothing.
pub fn ask_before_leaving(on: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    LISTENER.with(|slot| {
        let mut slot = slot.borrow_mut();
        match (on, slot.take()) {
            (true, None) => {
                let handler: Handler = Closure::new(|e: web_sys::Event| {
                    e.prevent_default();
                    // Older browsers ask only when the event carries a return value.
                    let _ = js_sys::Reflect::set(&e, &"returnValue".into(), &"".into());
                });
                if window
                    .add_event_listener_with_callback(
                        "beforeunload",
                        handler.as_ref().unchecked_ref(),
                    )
                    .is_ok()
                {
                    *slot = Some(handler);
                }
            }
            (true, Some(handler)) => *slot = Some(handler),
            (false, Some(handler)) => {
                let _ = window.remove_event_listener_with_callback(
                    "beforeunload",
                    handler.as_ref().unchecked_ref(),
                );
            }
            (false, None) => {}
        }
    });
}
