//! Which panes of the Markdown control are on the page (issue #267): the text to write or its preview, one at a time, picked with
//! the Write and Preview tabs or Ctrl+Alt+P (⌘⌥P on a Mac); the two side by side only when the person turns that on, on a window
//! wide enough for both. Plain rules, unit-tested; the control only draws what they say.

use dioxus::html::input_data::keyboard_types::Code;

/// One of the two tabs of the control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The text area, to write in.
    Write,
    /// What the text will look like.
    Preview,
}

impl Tab {
    /// The key of the tab (its test id ends with it, and the id of its pane).
    pub fn id(self) -> &'static str {
        match self {
            Tab::Write => "write",
            Tab::Preview => "preview",
        }
    }

    /// The tab of a key; anything else is Write.
    pub fn of(id: &str) -> Tab {
        if id == "preview" {
            Tab::Preview
        } else {
            Tab::Write
        }
    }

    /// The other tab: what the shortcut switches to.
    pub fn other(self) -> Tab {
        match self {
            Tab::Write => Tab::Preview,
            Tab::Preview => Tab::Write,
        }
    }
}

/// The tab shown when the field is drawn, before the person has picked one: Preview when the field has text (no one is
/// writing in a field that has just been drawn), Write when it is empty or the field has no preview at all.
pub fn first_tab(allowed: bool, has_text: bool) -> Tab {
    if allowed && has_text {
        Tab::Preview
    } else {
        Tab::Write
    }
}

/// The panes on the page, as (text area, preview): the chosen tab alone, both side by side only when the person asked for
/// that and the window has room for both, and the text area alone when the field has no preview.
pub fn panes(allowed: bool, tab: Tab, split: bool, wide: bool) -> (bool, bool) {
    if !allowed {
        (true, false)
    } else if split && wide {
        (true, true)
    } else {
        (tab == Tab::Write, tab == Tab::Preview)
    }
}

/// Is a key press the shortcut that switches between Write and Preview: the P key with Alt and Ctrl (⌥ and ⌘ on a Mac), no Shift.
/// The physical key is read, not the letter it types: on an Arabic layout the key reports another letter, and on a
/// Mac Option+P types a symbol. (Ctrl+Shift+P is not used: Firefox keeps it for a private window.)
pub fn is_switch(code: Code, command: bool, shift: bool, alt: bool) -> bool {
    command && alt && !shift && code == Code::KeyP
}

/// A key event as the shortcut sees it: `key` is the letter the layout types (ح on an Arabic layout) and is
/// never read; only the physical `code` counts.
pub fn is_switch_event(_key: &str, code: Code, command: bool, shift: bool, alt: bool) -> bool {
    is_switch(code, command, shift, alt)
}

/// The words the live region says after a tab is shown (the control turns them into the person's language).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// The text area is shown.
    Text,
    /// The preview is shown.
    Preview,
}

/// What a click on a tab changes: the tab now shown and what is said about it.
pub fn picked(id: &str) -> (Tab, Said) {
    let tab = Tab::of(id);
    (tab, if tab == Tab::Preview { Said::Preview } else { Said::Text })
}

/// What a switch of tab changes: the tab now shown, and side by side off (the chosen tab decides what shows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switched {
    pub tab: Tab,
    pub split: bool,
}

/// The state after the shortcut from `tab`: the other tab, never side by side. The tab shown, the words said and the pane that
/// gets the focus all follow from it.
pub fn switch(tab: Tab) -> Switched {
    Switched { tab: tab.other(), split: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_with_text_opens_on_its_preview_and_an_empty_one_on_write() {
        assert_eq!(first_tab(true, true), Tab::Preview);
        assert_eq!(first_tab(true, false), Tab::Write, "an empty text has nothing to preview");
        assert_eq!(first_tab(false, true), Tab::Write, "the field turned the preview off");
    }

    #[test]
    fn only_one_pane_shows_unless_side_by_side_is_on_and_fits() {
        assert_eq!(panes(true, Tab::Write, false, true), (true, false));
        assert_eq!(panes(true, Tab::Preview, false, true), (false, true));
        assert_eq!(panes(true, Tab::Preview, true, true), (true, true), "side by side on a wide window");
        assert_eq!(panes(true, Tab::Preview, true, false), (false, true), "a phone has no room: the tab decides");
        assert_eq!(panes(false, Tab::Preview, true, true), (true, false), "no preview: the text area alone");
    }

    #[test]
    fn ctrl_or_command_with_alt_and_p_switches_the_tab() {
        assert!(is_switch(Code::KeyP, true, false, true), "Ctrl+Alt+P, or ⌘⌥P on a Mac");
        assert!(!is_switch(Code::KeyP, true, true, true), "Ctrl+Shift+Alt+P is not it");
        assert!(!is_switch(Code::KeyP, true, true, false), "Ctrl+Shift+P: Firefox opens a private window");
        assert!(!is_switch(Code::KeyP, true, false, false), "Ctrl+P prints the page");
        assert!(!is_switch(Code::KeyP, false, false, true), "Alt+P alone is a letter on some layouts");
        assert!(!is_switch(Code::KeyO, true, false, true));
    }

    #[test]
    fn the_shortcut_reads_the_physical_key_so_a_non_latin_layout_works() {
        // On an Arabic layout the P key types ح: `key` is that letter, `code` is still KeyP.
        assert!(is_switch_event("ح", Code::KeyP, true, false, true));
        assert!(!is_switch_event("p", Code::KeyO, true, false, true), "the letter p on another key is not the shortcut");
    }

    #[test]
    fn a_click_on_a_tab_shows_it_and_says_so() {
        assert_eq!(picked("preview"), (Tab::Preview, Said::Preview));
        assert_eq!(picked("write"), (Tab::Write, Said::Text));
        assert_eq!(picked("anything"), (Tab::Write, Said::Text));
    }

    #[test]
    fn switching_from_side_by_side_turns_it_off_and_shows_the_other_tab() {
        assert_eq!(switch(Tab::Write), Switched { tab: Tab::Preview, split: false });
        assert_eq!(switch(Tab::Preview), Switched { tab: Tab::Write, split: false });
        let now = switch(Tab::Write);
        assert_eq!(panes(true, now.tab, now.split, true), (false, true), "side by side is off: the new tab alone shows");
    }

    #[test]
    fn the_tabs_have_keys_and_switch_to_each_other() {
        for tab in [Tab::Write, Tab::Preview] {
            assert_eq!(Tab::of(tab.id()), tab);
            assert_eq!(tab.other().other(), tab);
            assert_ne!(tab.other(), tab);
        }
        assert_eq!(Tab::of("anything"), Tab::Write);
    }
}
