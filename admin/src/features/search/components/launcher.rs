//! The button of the header that opens the global search, and the shortcut Ctrl+K (⌘K on a Mac) that opens it from anywhere, even while
//! typing in a field (the shortcut of a program, as the command palette of an editor is). On a wide window the button looks like a search box
//! in the middle of the bar, 240 px wide, with the shortcut in one key cap at its end; on a phone it is the search icon alone, a 44 px button
//! of the header's row (its word stays as its name for a screen reader).

use super::super::logic::opens_search;
use super::spotlight::Spotlight;
use crate::components::icons;
use crate::components::Kbd;
use crate::i18n::{isolate, t};
use crate::platform::keys::{on_apple, use_window_keys, KeyPress, OPEN_SEARCH};
use dioxus::prelude::*;

#[component]
pub fn Launcher() -> Element {
    let mut open = use_signal(|| false);
    super::super::pages::results::use_forget_unanswered();
    use_window_keys(move || {
        move |press: &KeyPress| {
            if !opens_search(&press.key, press.command) {
                return false;
            }
            let now = *open.peek();
            open.set(!now);
            true
        }
    });
    let (mark, letter) = if on_apple() {
        ("⌘".to_string(), t!("search-key-k"))
    } else {
        (t!("search-key-control"), t!("search-key-k"))
    };
    let shortcut = if on_apple() {
        format!("{mark}{letter}")
    } else {
        format!("{mark}+{letter}")
    };
    // One cap for the whole shortcut, as it is read ("Ctrl K"), so the hint is one even shape and not two caps of different widths.
    let cap = if on_apple() {
        format!("{mark}{letter}")
    } else {
        format!("{mark} {letter}")
    };
    rsx! {
        button {
            class: "btn btn-default search-launcher",
            r#type: "button",
            // Named by the word it shows (WCAG 2.5.3, label in name); the keys beside it are left out of the name.
            "aria-keyshortcuts": OPEN_SEARCH,
            "aria-haspopup": "dialog",
            title: t!("search-launcher-title", keys = isolate(&shortcut)),
            "data-testid": "search-launcher",
            onclick: move |_| open.set(true),
            {icons::icon("search", 16)}
            span { class: "search-launcher-text", {t!("search-launcher-text")} }
            span { class: "search-launcher-keys", "aria-hidden": "true", Kbd { "{cap}" } }
        }
        if open() {
            Spotlight { on_close: move |_| open.set(false) }
        }
    }
}
