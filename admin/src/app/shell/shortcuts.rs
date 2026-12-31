//! Keyboard shortcuts for the shell: `[` for the left sidebar, `]` for the
//! right panel. One window listener, removed when the shell goes away.

use crate::app::state::layout::{shortcut, Shortcut};
use crate::app::state::AppState;
use crate::platform::keys::{use_window_keys, KeyPress};
use dioxus::prelude::*;

pub fn use_shortcuts(st: AppState) {
    let messages = use_coroutine(move |mut rx: UnboundedReceiver<Shortcut>| async move {
        use futures_util::StreamExt;
        while let Some(s) = rx.next().await {
            match s {
                Shortcut::Nav => st.toggle_nav(),
                Shortcut::Aside => st.toggle_aside(),
                Shortcut::CloseOverlay => st.close_overlay(),
                // Done where the key was pressed, which has to know at once whether the page has a search box.
                Shortcut::Search => {}
            }
        }
    });
    use_window_keys(move || {
        let tx = messages.tx();
        move |press: &KeyPress| {
            let Some(s) = shortcut(&press.key, press.modified, press.typing) else {
                return false;
            };
            // The slash goes to the search box of the page; a page without one keeps it (the browser's own find).
            if s == Shortcut::Search {
                return crate::platform::focus::focus_found("[data-testid=search]");
            }
            // Escape also belongs to whatever is open on the page (a menu, a dialog): it is not taken.
            let taken = s != Shortcut::CloseOverlay;
            let _ = tx.unbounded_send(s);
            taken
        }
    });
}
