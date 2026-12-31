//! Catching a paste into a PIN. The framework gives no access to what is on the clipboard, so a
//! listener on the group element (`platform::clipboard`) reads the pasted text and hands it, with the
//! number of the box that had the focus, to the component through a signal. The listener is removed
//! with the component.

use crate::platform::clipboard::{on_paste, PasteListener};
use dioxus::prelude::*;

/// Listen for pastes on the element `group`; the signal holds the last pasted text and the box it
/// landed in until the component takes it.
pub fn use_paste(group: String) -> Signal<Option<(String, usize)>> {
    let pasted = use_signal(|| None::<(String, usize)>);
    let listener: Signal<Option<PasteListener>> = use_signal(|| None);
    let target = group.clone();
    use_effect(move || {
        let mut pasted = pasted;
        let mut listener = listener;
        if listener.peek().is_some() {
            return;
        }
        let found = on_paste(&target, move |text, at| pasted.set(Some((text, at))));
        if found.is_some() {
            listener.set(found);
        }
    });
    use_drop(move || {
        if let Some(l) = listener.peek().as_ref() {
            l.remove();
        }
    });
    pasted
}
