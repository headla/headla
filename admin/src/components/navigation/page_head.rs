//! The heading every page shares: title and description on the left, then a
//! menu of secondary actions, the primary action as a "+" button with a
//! tooltip and an accessible name, and the button for the right panel. A form page gives it a `bar`: the head is then one
//! toolbar with the title on the left and the buttons on the right, and it stays at the top of the page area while the form scrolls
//! (issues #255 and #276).

use super::shell::use_shell;
use super::title_break;
use crate::components::{icons, Popover, PopoverButton};
use crate::i18n::t;
use dioxus::prelude::*;

/// The page's main action, drawn as a "+" button (`label` is its tooltip and
/// accessible name: "Create item").
#[derive(Clone, PartialEq)]
pub struct Action {
    pub label: String,
    pub testid: String,
    pub on_click: EventHandler<()>,
    /// The label is written on the button, after the "+" ("+ New role"), for a page whose main action is better said than drawn.
    pub labelled: bool,
}

impl Action {
    pub fn new(label: &str, testid: &str, on_click: EventHandler<()>) -> Action {
        Action {
            label: label.into(),
            testid: testid.into(),
            on_click,
            labelled: false,
        }
    }

    /// The same action with its label on the button.
    pub fn labelled(mut self) -> Action {
        self.labelled = true;
        self
    }
}

/// An entry of the secondary-actions menu.
#[derive(Clone, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub testid: String,
    pub danger: bool,
    pub on_click: EventHandler<()>,
}

impl MenuItem {
    pub fn new(label: &str, testid: &str, on_click: EventHandler<()>) -> MenuItem {
        MenuItem {
            label: label.into(),
            testid: testid.into(),
            danger: false,
            on_click,
        }
    }

    pub fn danger(mut self) -> MenuItem {
        self.danger = true;
        self
    }

    /// A red entry that deletes after asking: it only sets `confirm`, and the page shows its confirmation for it.
    pub fn asks_to_delete(label: &str, testid: &str, mut confirm: Signal<bool>) -> MenuItem {
        MenuItem::new(label, testid, EventHandler::new(move |_| confirm.set(true))).danger()
    }
}

/// The "…" button and its list of secondary actions.
#[component]
fn MoreMenu(items: Vec<MenuItem>) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        PopoverButton {
            id: "page-menu", open, menu: true, label: t!("components-page-head-more-actions"),
            testid: "page-menu", class: "btn btn-default icon-btn",
            {icons::icon("ellipsis", 18)}
        }
        Popover { id: "page-menu", open, menu: true, label: t!("components-page-head-more-actions"), testid: "page-menu-list",
            for item in items.iter() {
                button {
                    key: "{item.testid}",
                    class: if item.danger { "menu-item danger" } else { "menu-item" },
                    r#type: "button",
                    role: "menuitem",
                    tabindex: "-1",
                    "data-testid": "{item.testid}",
                    onclick: {
                        let go = item.on_click;
                        move |_| { open.set(false); go.call(()); }
                    },
                    "{item.label}"
                }
            }
        }
    }
}

/// The "+" button of the page's main action.
#[component]
fn PrimaryButton(action: Action) -> Element {
    rsx! {
        button {
            class: if action.labelled { "btn btn-filled" } else { "btn btn-filled icon-btn plus" },
            r#type: "button",
            "aria-label": "{action.label}",
            "data-testid": "{action.testid}",
            onclick: move |_| action.on_click.call(()),
            {icons::icon("plus", 16)}
            if action.labelled { "{action.label}" }
        }
    }
}

/// Opens and closes the right panel.
#[component]
pub(super) fn AsideToggle() -> Element {
    // A page with nothing to show has no panel, so no button for it.
    let Some(shell) = use_shell().filter(|s| s.aside_available.call(())) else {
        return rsx! {};
    };
    let open = shell.aside_open.call(());
    rsx! {
        button {
            class: if open { "btn btn-default icon-btn aside-toggle active" } else { "btn btn-default icon-btn aside-toggle" },
            r#type: "button",
            "aria-label": if open { t!("components-page-head-hide-details") } else { t!("components-page-head-show-details") },
            "data-testid": "toggle-aside",
            onclick: move |_| shell.toggle_aside.call(()),
            {icons::icon("panel-right", 18)}
        }
    }
}

#[component]
pub fn PageHead(
    title: String,
    #[props(default)] subtitle: String,
    #[props(default)] mono: bool,
    /// Drawn before the title (a collection's icon).
    #[props(default = VNode::empty())]
    lead: Element,
    /// The icon of the page's tile before the title (one of the chrome's icons), for a page that has no `lead` of its own: every page
    /// header has its tile (issue #341).
    #[props(default)]
    icon: String,
    /// The primary action ("+").
    #[props(default)]
    action: Option<Action>,
    /// Secondary actions, in a menu.
    #[props(default)]
    more: Vec<MenuItem>,
    /// Extra buttons (Save, Cancel) between the title and the menu.
    #[props(default)]
    children: Element,
    /// The name of the toolbar when the head is one: it then sticks to the top of the page area while the page scrolls.
    #[props(default)]
    bar: String,
    /// What the title says when the pointer rests on it (a description that has no line of its own).
    #[props(default)]
    hint: String,
    /// A short state of the page next to the title ("Saved", "Unsaved changes"), said to a screen reader when it changes (issue #317).
    #[props(default)]
    status: String,
    /// One short word for `status`, drawn in its place where the title leaves no room for the whole text (issue #1023); a screen reader
    /// always reads the whole one, and it is the tooltip.
    #[props(default)]
    status_short: String,
    /// On a phone the title has the whole first row and the buttons the row under the description (a long title is never squeezed beside them).
    #[props(default)]
    stacked: bool,
) -> Element {
    let sticky = !bar.is_empty();
    // The title of a toolbar is cut with an ellipsis when the buttons need the room (the whole title is its tooltip, with the description).
    let tip = match (sticky, hint.is_empty()) {
        (false, true) => None,
        (false, false) => Some(hint.clone()),
        (true, true) => Some(title.clone()),
        (true, false) => Some(format!("{title}: {hint}")),
    };
    rsx! {
        div { class: if sticky { "page-head sticky" } else if stacked { "page-head stacked" } else { "page-head" }, "data-testid": if sticky { "action-bar" } else { "" },
            {lead}
            if !icon.is_empty() {
                span { class: "coll-tile", "data-testid": "page-tile", {icons::icon(&icon, 22)} }
            }
            div { class: "grow",
                // The state is a chip beside the title, not a second subtitle under it (issue #342).
                div { class: "title-row",
                    h1 { class: if title.contains(char::is_whitespace) { "title" } else { "title unbroken" }, tabindex: "-1", "data-testid": "page-title", title: tip,
                        // One inner span: a clamped title is a box that lays out its children, so the pieces stay in one inline run. An address
                        // breaks after its `@` and its dots (`title_break`), so on a phone it wraps to a second line (issue #707).
                        span { for (i, piece) in title_break::pieces(&title).into_iter().enumerate() { Fragment { key: "{i}", "{piece}" wbr {} } } }
                    }
                    // On a toolbar the chip keeps its place even when it says nothing, so a change does not move the bar (issue #363).
                    if !status.is_empty() || sticky {
                        span { class: if status.is_empty() { "save-state empty" } else if status_short.is_empty() { "save-state" } else { "save-state fits" }, role: "status",
                            "aria-hidden": if status.is_empty() { "true" } else { "false" }, "data-testid": "save-state",
                            span { class: "save-chip", title: (!status_short.is_empty()).then(|| status.clone()), "data-short": (!status_short.is_empty()).then(|| status_short.clone()),
                                span { class: "save-words", "{status}" } } }
                    }
                }
                // A description that repeats the title (a user with no name: the address is both) is left out.
                if !subtitle.is_empty() && subtitle != title {
                    p { class: if mono { "subtitle mono" } else { "subtitle" },
                        for (i, piece) in title_break::pieces(&subtitle).into_iter().enumerate() { Fragment { key: "{i}", "{piece}" wbr {} } }
                    }
                }
            }
            div { class: "page-actions", role: if sticky { "toolbar" } else { "" }, "aria-label": if sticky { bar.clone() } else { String::new() },
                {children}
                if !more.is_empty() { MoreMenu { items: more } }
                if let Some(a) = action { PrimaryButton { action: a } }
                AsideToggle {}
            }
        }
    }
}
