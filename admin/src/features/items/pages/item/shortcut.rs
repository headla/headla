//! Ctrl+S (⌘S on a Mac) saves the item and stays on the form, wherever the keyboard focus is (also in a box: the browser's own "save the
//! page" is stopped). One window listener, taken away when the page goes. For a person who may not save the item the key is still taken
//! and does nothing (issue #545).

use super::actions::{self, After};
use super::Editing;
use crate::app::state::{AppState, CollectionInfo};
use crate::platform::keys::{use_window_keys, KeyPress};
use dioxus::prelude::*;

/// Is the press the save shortcut: `S` with Ctrl or Meta held?
pub fn is_save(press: &KeyPress) -> bool {
    press.command && press.key.eq_ignore_ascii_case("s")
}

pub fn use_save_shortcut(st: AppState, info: CollectionInfo, ed: Editing) {
    let messages = use_coroutine(move |mut rx: UnboundedReceiver<()>| {
        let info = info.clone();
        async move {
            use futures_util::StreamExt;
            while rx.next().await.is_some() {
                // A question about leaving is open: the keyboard belongs to it. One who may only read has nothing to save.
                let editing = ed.item_id.peek().is_some();
                let may = ed.rights(&st, &info).saves(editing, info.is_single);
                if st.leaving.peek().is_none() && may {
                    actions::save(st, info.clone(), ed, After::Stay);
                }
            }
        }
    });
    use_window_keys(move || {
        let tx = messages.tx();
        move |press: &KeyPress| {
            let taken = is_save(press);
            if taken {
                let _ = tx.unbounded_send(());
            }
            taken
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, command: bool, modified: bool) -> KeyPress {
        KeyPress {
            key: key.into(),
            modified,
            command,
            typing: true,
        }
    }

    #[test]
    fn s_with_ctrl_or_meta_is_the_save_shortcut_and_nothing_else_is() {
        assert!(is_save(&press("s", true, true)));
        assert!(is_save(&press("S", true, true)), "caps lock, or shift");
        assert!(!is_save(&press("s", false, false)), "typing an s");
        assert!(!is_save(&press("s", false, true)), "alt alone");
        assert!(!is_save(&press("a", true, true)));
    }
}
