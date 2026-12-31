//! Listening for key presses on the whole window: what a key press is in plain Rust types, and a listener that is taken away when
//! its owner goes.

use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// A key press, as much of it as the admin reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPress {
    /// The `key` of the press: `Escape`, `[`, `a`, …
    pub key: String,
    /// Ctrl, Alt or Meta is held (Shift alone does not count).
    pub modified: bool,
    /// Ctrl or Meta (the command key) is held: a shortcut of the program, as `Ctrl+S` and `⌘S` are.
    pub command: bool,
    /// The press goes into something the person types in (a box, a text area, a menu of choices, an editable area).
    pub typing: bool,
}

/// Is an element with this tag and `contenteditable` value one that takes typing?
pub fn takes_typing(tag: &str, contenteditable: Option<&str>) -> bool {
    matches!(tag, "INPUT" | "TEXTAREA" | "SELECT") || contenteditable.is_some_and(|v| v != "false")
}

/// The `aria-keyshortcuts` value of Ctrl+Alt+P and ⌘⌥P, in the names that attribute uses (WAI-ARIA 1.2): the shortcut of the
/// Markdown control that switches between Write and Preview (issue #267). Not Ctrl+Shift+P: Firefox keeps that one (issue #437).
pub const SWITCH_TAB: &str = "Control+Alt+P Meta+Alt+P";

/// The `aria-keyshortcuts` value of Ctrl+K and ⌘K: the shortcut that opens the global search (issue #29).
pub const OPEN_SEARCH: &str = "Control+K Meta+K";

/// The `aria-keyshortcuts` value of Ctrl+S and ⌘S: the shortcut that saves and stays (shown by the tooltip of the save menu button, #511).
pub const SAVE_STAY: &str = "Control+S Meta+S";

/// Is this browser on a Mac (or an iPad or iPhone), where shortcuts are written with ⌘ rather than Ctrl? Read from the
/// browser's own platform name; false when there is no window (the shortcut is then written the Ctrl way).
pub fn on_apple() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().platform().ok())
        .is_some_and(|p| apple_platform(&p))
}

/// Does a `navigator.platform` value name an Apple system? (`MacIntel`, `iPhone`, `iPad`, …)
pub fn apple_platform(platform: &str) -> bool {
    let p = platform.to_ascii_lowercase();
    p.starts_with("mac")
        || p.starts_with("iphone")
        || p.starts_with("ipad")
        || p.starts_with("ipod")
}

type Handler = Closure<dyn FnMut(web_sys::KeyboardEvent)>;

/// A listener for `keydown` on the window. [`KeyListener::remove`] takes it away.
pub struct KeyListener {
    closure: Handler,
}

impl std::fmt::Debug for KeyListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyListener").finish_non_exhaustive()
    }
}

/// Whether the target of the event takes typing.
fn typing_in(e: &web_sys::KeyboardEvent) -> bool {
    let target = e
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
    target.is_some_and(|el| {
        takes_typing(
            &el.tag_name(),
            el.get_attribute("contenteditable").as_deref(),
        )
    })
}

/// Listen for key presses on the window. `f` answers whether it took the press, and then the browser's own action for it is
/// stopped. None when there is no window.
pub fn on_key(mut f: impl FnMut(&KeyPress) -> bool + 'static) -> Option<KeyListener> {
    let closure: Handler = Closure::new(move |e: web_sys::KeyboardEvent| {
        let press = KeyPress {
            key: e.key(),
            modified: e.ctrl_key() || e.alt_key() || e.meta_key(),
            command: e.ctrl_key() || e.meta_key(),
            typing: typing_in(&e),
        };
        if f(&press) {
            e.prevent_default();
        }
    });
    let window = web_sys::window()?;
    window
        .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
        .ok()?;
    Some(KeyListener { closure })
}

impl KeyListener {
    /// Stop listening.
    pub fn remove(self) {
        if let Some(window) = web_sys::window() {
            let _ = window.remove_event_listener_with_callback(
                "keydown",
                self.closure.as_ref().unchecked_ref(),
            );
        }
    }
}

/// Listen to the key presses of the window while the component that calls this is on the page: `make` gives the handler
/// once, and the listener goes with the component. The handler says whether it took the press (the browser then does nothing
/// of its own with it).
pub fn use_window_keys<F: FnMut(&KeyPress) -> bool + 'static>(make: impl FnOnce() -> F) {
    let listener = dioxus::prelude::use_hook(move || Rc::new(RefCell::new(on_key(make()))));
    dioxus::prelude::use_drop(move || {
        if let Some(l) = listener.borrow_mut().take() {
            l.remove();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_and_editable_areas_take_typing_and_the_rest_does_not() {
        for tag in ["INPUT", "TEXTAREA", "SELECT"] {
            assert!(takes_typing(tag, None), "{tag}");
        }
        assert!(takes_typing("DIV", Some("true")));
        assert!(takes_typing("DIV", Some("")), "an empty value is `true`");
        assert!(takes_typing("DIV", Some("plaintext-only")));
        assert!(!takes_typing("DIV", Some("false")));
        assert!(!takes_typing("BUTTON", None));
        assert!(
            !takes_typing("input", None),
            "tag names are upper case in an HTML page"
        );
    }

    // Closest test: `boxes_and_editable_areas_take_typing_and_the_rest_does_not` (a rule about elements, this one about a constant).
    #[test]
    fn the_tab_switch_shortcut_leaves_the_browsers_private_window_alone() {
        assert!(
            !SWITCH_TAB.contains("Shift"),
            "Ctrl+Shift+P opens a private window in Firefox"
        );
        assert_eq!(SWITCH_TAB, "Control+Alt+P Meta+Alt+P");
    }

    // Closest test: `boxes_and_editable_areas_take_typing_and_the_rest_does_not` above; it is about elements, this one about
    // the platform name, so it cannot hold these cases without mixing two rules in one test.
    #[test]
    fn apple_systems_are_told_apart_by_their_platform_name() {
        for p in ["MacIntel", "macOS", "iPhone", "iPad", "iPod touch"] {
            assert!(apple_platform(p), "{p}");
        }
        for p in ["Win32", "Linux x86_64", "", "Android"] {
            assert!(!apple_platform(p), "{p}");
        }
    }
}
