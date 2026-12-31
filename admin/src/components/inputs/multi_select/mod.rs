//! MultiSelect: several choices from a list (WAI-ARIA Authoring Practices "Combobox" with a
//! multi-select "Listbox"). The chosen options are chips in the field, each with a remove button;
//! the field opens a list with a search box where Enter (or a click) switches an option on or off
//! and the list stays open. Backspace in an empty search takes the last chip out. A short list has
//! "Select all" and "Clear".

use crate::components::icons;
use crate::components::inputs::frame::field_props;
use crate::components::listbox::state::{use_list_state, ListState};
use crate::components::listbox::Opt;
use crate::components::select::SearchBox;
use crate::components::Popover;
use crate::i18n::{isolate, t};
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;

/// Lists up to this long get "Select all".
const ALL_UP_TO: usize = 8;

/// `value` with `item` switched on or off, in the order of `options`.
pub fn flipped(options: &[Opt], value: &[String], item: &str) -> Vec<String> {
    options
        .iter()
        .map(|o| &o.value)
        .filter(|v| (v.as_str() == item) != value.contains(v))
        .cloned()
        .collect()
}

field_props! {
    /// What a MultiSelect is given.
    pub struct MultiProps {
        pub value: Vec<String>,
        pub options: Vec<Opt>,
        pub onchange: EventHandler<Vec<String>>,
        #[props(default = t!("components-multi-select-choose").to_string())]
        pub placeholder: String,
        /// Offer "Select all" (by default for lists of up to eight).
        #[props(default)]
        pub select_all: Option<bool>,
        /// What the list says while the real options are on their way (empty: they are there). Until then the options only draw the chips:
        /// none can be taken out, and the list offers none of them (issue #1698).
        #[props(default)]
        pub waiting: String,
    }
}

/// The chosen options as chips, each with a button that takes it out.
#[component]
fn Chips(props: MultiProps) -> Element {
    let MultiProps {
        value,
        options,
        onchange,
        testid,
        disabled,
        readonly,
        waiting,
        ..
    } = props;
    rsx! {
        for o in options.iter().filter(|o| value.contains(&o.value)) {
            span { key: "{o.value}", class: "chip",
                "{o.label}"
                if !waiting.is_empty() {
                    // The room of the button, so the chip keeps its size when the button comes.
                    span { class: "chip-room", "aria-hidden": "true" }
                } else if !disabled && !readonly {
                    button {
                        class: "icon-tip", r#type: "button", "aria-label": t!("components-multi-select-remove", label = isolate(&o.label)),
                        "data-testid": "{testid}-remove-{o.value}",
                        onclick: {
                            let (options, value, item) = (options.clone(), value.clone(), o.value.clone());
                            move |_| onchange.call(flipped(&options, &value, &item))
                        },
                        {icons::icon("x", 16)}
                    }
                }
            }
        }
    }
}

/// "Select all" and "Clear" under the list.
#[component]
fn Tools(options: Vec<Opt>, testid: String, onchange: EventHandler<Vec<String>>) -> Element {
    let all: Vec<String> = options
        .iter()
        .filter(|o| !o.disabled)
        .map(|o| o.value.clone())
        .collect();
    rsx! {
        div { class: "lb-tools",
            button { class: "btn btn-subtle btn-sm", r#type: "button", "data-testid": "{testid}-all",
                onclick: move |_| onchange.call(all.clone()), {t!("components-multi-select-select-all")} }
            button { class: "btn btn-subtle btn-sm", r#type: "button", "data-testid": "{testid}-none",
                onclick: move |_| onchange.call(vec![]), {t!("common-clear")} }
        }
    }
}

/// The button that opens the list, after the chips.
#[component]
fn OpenButton(multi: MultiProps, st: ListState, list: String) -> Element {
    let all: Vec<usize> = (0..multi.options.len()).collect();
    let text = if multi.value.is_empty() {
        multi.placeholder.clone()
    } else if multi.disabled || multi.readonly {
        String::new()
    } else {
        t!("components-multi-select-add")
    };
    let label = if multi.aria_label.is_empty() {
        multi.placeholder.clone()
    } else {
        multi.aria_label.clone()
    };
    rsx! {
        button {
            id: "{multi.id}", class: "select-trigger multi-trigger", r#type: "button", role: "combobox",
            disabled: multi.disabled || multi.readonly, "aria-haspopup": "listbox", "aria-controls": "{list}",
            "aria-expanded": if (st.open)() { "true" } else { "false" }, "aria-label": "{label}",
            "data-testid": "{multi.testid}-open",
            onclick: move |_| st.open_at(&multi.options, &all, None),
            span { class: "select-placeholder", "{text}" }
        }
    }
}

#[component]
pub fn MultiSelect(props: MultiProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("multi")
        } else {
            given
        }
    });
    let props = MultiProps { id, ..props };
    let st = use_list_state();
    let (list, box_id) = (format!("{}-list", props.id), format!("{}-box", props.id));
    let waits = !props.waiting.is_empty();
    let all = !waits && props.select_all.unwrap_or(props.options.len() <= ALL_UP_TO);
    let onchange = props.onchange;
    let (options, empty) = match waits {
        true => (vec![], props.waiting.clone()),
        false => (
            props.options.clone(),
            t!("components-listbox-nothing-found"),
        ),
    };
    let toggle = {
        let (options, value) = (options.clone(), props.value.clone());
        move |i: usize| onchange.call(flipped(&options, &value, &options[i].value))
    };
    let value = props.value.clone();
    let back = move |()| {
        if !waits {
            onchange.call(value[..value.len().saturating_sub(1)].to_vec());
        }
    };
    let class = box_class(
        "field-box multi-box",
        props.invalid,
        props.disabled,
        props.readonly,
    );
    rsx! {
        div { id: "{box_id}", class, "data-testid": "{props.testid}", "aria-busy": if waits { "true" } else { "false" },
            Chips { ..props.clone() }
            OpenButton { multi: MultiProps { options: options.clone(), ..props.clone() }, st, list: list.clone() }
            Popover { id: props.id.clone(), anchor: box_id.clone(), open: st.open, label: "{props.placeholder}", match_width: true,
                first: "input", align_start: true, testid: "{props.testid}-popover",
                SearchBox { id: list, options: options.clone(), st, selected: props.value.clone(), multi: true, on_pick: toggle, on_empty_backspace: back, empty }
                if all { Tools { options, testid: props.testid.clone(), onchange: props.onchange } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<Opt> {
        ["a", "b", "c"]
            .iter()
            .map(|v| Opt::new(*v, v.to_uppercase()))
            .collect()
    }

    #[test]
    fn flipping_switches_one_option_and_keeps_the_order_of_the_options() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(flipped(&opts(), &v(&["c"]), "a"), v(&["a", "c"]));
        assert_eq!(flipped(&opts(), &v(&["a", "c"]), "a"), v(&["c"]));
        assert_eq!(flipped(&opts(), &v(&[]), "b"), v(&["b"]));
    }

    #[test]
    fn values_that_are_not_options_are_dropped() {
        let v = vec!["zzz".to_string()];
        assert_eq!(flipped(&opts(), &v, "a"), vec!["a".to_string()]);
    }
}
