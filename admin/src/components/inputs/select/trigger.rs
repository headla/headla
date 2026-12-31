//! The parts of a Select that sit in the field: the combobox button that shows the chosen option,
//! the clear button, and the list under it (a search box and the options, or the options alone).

use super::search::SearchBox;
use crate::components::icons;
use crate::components::listbox::state::ListState;
use crate::components::listbox::{Listbox, Opt};
use crate::components::lucide::Lucide;
use crate::i18n::t;
use dioxus::prelude::*;

/// What the field shows for the chosen option: its dot, icon and label.
#[component]
fn Shown(option: Opt) -> Element {
    rsx! {
        if !option.dot.is_empty() {
            span { class: "lb-dot", style: "background:{option.dot}", "aria-hidden": "true" }
        }
        if !option.icon.is_empty() {
            Lucide { name: option.icon.clone(), size: 16 }
        }
        span { class: "select-value", title: "{option.label}", "{option.label}" }
    }
}

/// What a Select says about itself to assistive technology and to tests.
#[derive(Clone, PartialEq, Default)]
pub struct Names {
    pub id: String,
    pub list: String,
    pub testid: String,
    pub aria_label: String,
    pub placeholder: String,
}

/// How a Select is drawn: its state.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Flags {
    pub open: bool,
    pub disabled: bool,
    pub readonly: bool,
    pub invalid: bool,
}

/// The combobox button.
#[component]
pub fn Trigger(
    names: Names,
    flags: Flags,
    value: String,
    shown: Option<Opt>,
    /// The id of the option the arrow keys are on (a field without a search box).
    active: Option<String>,
    on_key: EventHandler<KeyboardEvent>,
    on_click: EventHandler<()>,
) -> Element {
    let Names {
        id,
        list,
        testid,
        aria_label,
        placeholder,
    } = names;
    rsx! {
        button {
            id: "{id}",
            class: "select-trigger",
            r#type: "button",
            role: "combobox",
            disabled: flags.disabled,
            "aria-haspopup": "listbox",
            "aria-expanded": if flags.open { "true" } else { "false" },
            "aria-controls": "{list}",
            "aria-readonly": if flags.readonly { "true" } else { "false" },
            "aria-invalid": if flags.invalid { "true" } else { "false" },
            "aria-label": if aria_label.is_empty() { None } else { Some(aria_label) },
            "aria-activedescendant": active,
            "data-testid": "{testid}",
            "data-value": "{value}",
            onclick: move |_| on_click.call(()),
            onkeydown: move |e| on_key.call(e),
            match shown {
                Some(option) => rsx! { Shown { option } },
                None => rsx! { span { class: "select-placeholder", "{placeholder}" } },
            }
        }
    }
}

/// The button that empties a field that may be empty.
#[component]
pub fn ClearButton(testid: String, onclear: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "select-clear icon-tip",
            r#type: "button",
            "aria-label": t!("common-clear"),
            "data-testid": "{testid}-clear",
            onclick: move |_| onclear.call(()),
            {icons::icon("x", 16)}
        }
    }
}

/// The list under the field: a search box with the options, or the options alone.
#[component]
pub fn Panel(
    list: String,
    label: String,
    options: Vec<Opt>,
    shown: Vec<usize>,
    selected: Vec<String>,
    search: bool,
    st: ListState,
    on_pick: EventHandler<usize>,
) -> Element {
    if search {
        return rsx! { SearchBox { id: list, options, st, on_pick, selected } };
    }
    rsx! {
        Listbox { id: list, label, options, shown, selected, active: st.active, on_pick }
    }
}
