//! Gallery: what opens over the page (issue #406): Modal, Drawer (a modal at the side), Popover, Menu and Tooltip, each
//! with the button that opens it. The self-test opens each one (`steps/ui/gallery.rs`) and measures its parts
//! (`steps/ui/overlay_look.rs`).

use super::{Demo, Section};
use crate::components::icons::icon;
use crate::components::{
    rect_of, MenuDivider, MenuLabel, Modal, Popover, PopoverButton, Rect, Tabs, TextField, Tooltip,
};
use dioxus::prelude::*;

/// The body of the dialog and the sheet: a sentence and the two buttons of its footer.
#[component]
fn DialogBody(close: EventHandler<()>, testid: String) -> Element {
    rsx! {
        p { style: "margin:0", "The collection keeps its items and its fields; only the name people see changes." }
        div { class: "modal-foot",
            button { class: "btn btn-default", r#type: "button", "data-testid": "{testid}-cancel", onclick: move |_| close.call(()), "Cancel" }
            button { class: "btn btn-filled", r#type: "button", "data-testid": "{testid}-save", onclick: move |_| close.call(()), "Rename" }
        }
    }
}

/// The top of the sheet: a row of tabs, then the field. The focus skips the tabs and goes to the field when the sheet opens.
#[component]
fn SheetFields() -> Element {
    let (part, mut name) = (
        use_signal(|| "name".to_string()),
        use_signal(|| "Articles".to_string()),
    );
    let tabs = vec![
        ("name".to_string(), "Name".to_string()),
        ("note".to_string(), "Note".to_string()),
    ];
    rsx! {
        Tabs { tabs, active: part, prefix: "g-sheet-tab", testid: "g-sheet-tabs" }
        TextField { label: "Name", value: name(), oninput: move |v| name.set(v), testid: "g-sheet-name" }
    }
}

#[component]
fn ModalDemos() -> Element {
    let (mut modal, mut drawer) = (use_signal(|| false), use_signal(|| false));
    rsx! {
        Demo { title: "Modal",
            button { class: "btn btn-default", r#type: "button", "data-testid": "g-modal-open", onclick: move |_| modal.set(true), "Open the dialog" }
            if modal() {
                Modal { title: "Rename the collection", testid: "g-modal", on_close: move |_| modal.set(false),
                    DialogBody { testid: "g-modal", close: move |_| modal.set(false) }
                }
            }
        }
        Demo { title: "Drawer",
            button { class: "btn btn-default", r#type: "button", "data-testid": "g-drawer-open", onclick: move |_| drawer.set(true), "Open the sheet" }
            if drawer() {
                Modal { title: "Rename the collection", testid: "g-drawer", side: true, on_close: move |_| drawer.set(false),
                    SheetFields {}
                    DialogBody { testid: "g-drawer", close: move |_| drawer.set(false) }
                }
            }
        }
    }
}

/// One item of the sample menu: an icon, the words, and whether it can be chosen or deletes something.
#[component]
fn Item(
    name: String,
    glyph: String,
    #[props(default)] disabled: bool,
    #[props(default)] danger: bool,
) -> Element {
    let class = if danger {
        "menu-item menu-item-row danger"
    } else {
        "menu-item menu-item-row"
    };
    rsx! {
        button { class, r#type: "button", role: "menuitem", tabindex: "-1", disabled,
            span { class: "menu-item-icon", {icon(&glyph, 16)} }
            "{name}"
        }
    }
}

#[component]
fn PopoverDemos() -> Element {
    let (popover, menu) = (use_signal(|| false), use_signal(|| false));
    rsx! {
        Demo { title: "Popover", room: "demo-room-popover",
            PopoverButton { id: "g-popover", open: popover, label: "", class: "btn btn-default", testid: "g-popover-open", "Show the details" }
            Popover { id: "g-popover", open: popover, label: "Details", align_start: true, width: 280.0, testid: "g-popover",
                p { style: "margin:0 0 0.75rem", "Items are saved as drafts until someone with the right to publish them does." }
                button { class: "btn btn-default btn-sm", r#type: "button", "Got it" }
            }
        }
        Demo { title: "Menu", room: "demo-room-menu",
            PopoverButton { id: "g-menu", open: menu, label: "", menu: true, class: "btn btn-default", testid: "g-menu-open", "Open the menu" }
            Popover { id: "g-menu", open: menu, label: "Actions", menu: true, align_start: true, width: 220.0, testid: "g-menu",
                MenuLabel { text: "Collection", testid: "g-menu-label" }
                Item { name: "Settings", glyph: "settings" }
                Item { name: "Duplicate", glyph: "copy" }
                Item { name: "Export", glyph: "download", disabled: true }
                MenuDivider {}
                MenuLabel { text: "Danger zone" }
                Item { name: "Delete the collection", glyph: "trash", danger: true }
            }
        }
    }
}

/// A button with a tooltip: shown while the pointer is over it or it has the focus; Escape hides it.
#[component]
fn TooltipDemo() -> Element {
    let mut at = use_signal(|| None::<Rect>);
    let mut show = move || at.set(rect_of("g-tooltip-target"));
    rsx! {
        Demo { title: "Tooltip", room: "demo-room-tooltip",
            button {
                id: "g-tooltip-target", class: "btn btn-default", r#type: "button", "data-testid": "g-tooltip-target",
                "aria-describedby": if at().is_some() { Some("g-tooltip") } else { None },
                onmouseenter: move |_| show(), onfocus: move |_| show(),
                onmouseleave: move |_| at.set(None), onblur: move |_| at.set(None),
                onkeydown: move |e| if e.key() == Key::Escape { at.set(None) },
                "Point at me"
            }
            if let Some(anchor) = at() {
                Tooltip { id: "g-tooltip", text: "Copies the address of this page", anchor, align_start: true, on_enter: |_| {}, on_leave: move |_| at.set(None) }
            }
        }
    }
}

#[component]
pub fn OverlaySections() -> Element {
    rsx! {
        Section { id: "overlays", title: "Modal, Drawer, Popover, Menu and Tooltip", note: "What opens over the page. Escape closes each one and gives the focus back.",
            ModalDemos {}
            PopoverDemos {}
            TooltipDemo {}
        }
    }
}
