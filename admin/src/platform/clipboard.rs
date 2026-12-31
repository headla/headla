//! The clipboard: putting text on it, and catching a paste into a group of boxes.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// Put `text` on the clipboard; true when the browser allowed it.
pub async fn copy_text(text: &str) -> bool {
    let Some(clipboard) = web_sys::window().map(|w| w.navigator().clipboard()) else {
        return false;
    };
    wasm_bindgen_futures::JsFuture::from(clipboard.write_text(text))
        .await
        .is_ok()
}

type Handler = Closure<dyn FnMut(web_sys::ClipboardEvent)>;

/// A listener for pastes on an element; `remove` takes it away.
pub struct PasteListener {
    group: String,
    closure: Handler,
}

/// The number of the box that has the focus (the id ends in `-3` for box 3), 0 when none has.
fn focused_box(prefix: &str) -> usize {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .map(|el| el.id())
        .and_then(|id| id.strip_prefix(prefix).and_then(|n| n.parse().ok()))
        .unwrap_or(0)
}

/// Listen for pastes on the element `group`; `f` gets the pasted text and the number of the box
/// (the id of a box is `group-<n>`) that had the focus. None when the element is not on the page.
pub fn on_paste(group: &str, mut f: impl FnMut(String, usize) + 'static) -> Option<PasteListener> {
    let prefix = format!("{group}-");
    let closure: Handler = Closure::new(move |e: web_sys::ClipboardEvent| {
        let text = e
            .clipboard_data()
            .and_then(|d| d.get_data("text").ok())
            .unwrap_or_default();
        e.prevent_default();
        f(text, focused_box(&prefix));
    });
    let el = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(group))?;
    let _ = el.add_event_listener_with_callback("paste", closure.as_ref().unchecked_ref());
    Some(PasteListener {
        group: group.to_string(),
        closure,
    })
}

impl PasteListener {
    /// Stop listening.
    pub fn remove(&self) {
        let el = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(&self.group));
        if let Some(el) = el {
            let _ = el.remove_event_listener_with_callback(
                "paste",
                self.closure.as_ref().unchecked_ref(),
            );
        }
    }
}
