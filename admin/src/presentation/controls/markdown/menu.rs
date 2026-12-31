//! The small menu at the end of the Markdown control's toolbar (issue #267; an icon button like a tab, with the tooltip "View options", on a phone too, where its row is off and says why): "Side by side" is a row with a
//! switch and the words On or Off, which shows whether the text and its preview stand next to each other (off by default).
//! The shortcut that switches between Write and Preview is the tooltip of the tabs, not part of this menu.

use crate::components::{icons, Popover, PopoverButton};
use crate::i18n::{isolate, t};
use crate::platform::keys::on_apple;
use dioxus::prelude::*;

/// The sentence that names the shortcut (the tooltip of the tabs), in the keys of the person's own system.
pub fn shortcut_sentence() -> String {
    // The keys of the person's own system only: ⌘⇧P on an Apple system, Ctrl+Shift+P elsewhere (never both).
    let keys = if on_apple() { t!("controls-markdown-keys-apple") } else { t!("controls-markdown-keys-other") };
    t!("controls-markdown-shortcut", keys = isolate(&keys))
}

/// The menu button and its menu; `split` is whether the two panes stand side by side.
#[component]
pub fn SideBySide(label: String, testid: String, split: Signal<bool>, wide: bool) -> Element {
    let mut open = use_signal(|| false);
    let mut split = split;
    let id = format!("{testid}-view-menu");
    let name = t!("controls-markdown-view-options", label = isolate(&label));
    let on = split();
    rsx! {
        PopoverButton { id: id.clone(), open, menu: true, label: name.clone(), testid: "{id}",
            class: "tab-btn icon-btn md-menu-btn",
            {icons::icon("panel-right", 20)}
        }
        Popover { id: id.clone(), open, menu: true, label: name, testid: "{id}-list", first: "[role=menuitemcheckbox]", width: Some(300.0),
            button {
                class: if on { "menu-item menu-item-row md-switch-row on" } else { "menu-item menu-item-row md-switch-row" },
                r#type: "button", role: "menuitemcheckbox", tabindex: "-1", disabled: !wide,
                title: if wide { None } else { Some(t!("controls-markdown-needs-wider")) },
                "aria-checked": if on { "true" } else { "false" },
                "data-testid": "{testid}-side-by-side",
                onclick: move |_| { open.set(false); split.set(wide && !on); },
                span { class: "menu-title md-switch-words", {t!("controls-markdown-side-by-side")} }
                span { class: "switch-track", "aria-hidden": "true", "data-testid": "{testid}-side-by-side-switch" }
                span { class: "switch-label md-switch-state", "data-testid": "{testid}-side-by-side-state",
                    if on { {t!("controls-markdown-state-on")} } else { {t!("controls-markdown-state-off")} } }
            }
        }
    }
}
