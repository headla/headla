//! Autocomplete (WAI-ARIA Authoring Practices "Combobox" with list autocomplete): a text field that
//! suggests as a person types. The field is `role="combobox"` with `aria-autocomplete="list"`; the
//! suggestions are a listbox in the shared popover while DOM focus stays in the field. Arrow Down
//! and Up move through the suggestions, Enter takes the active one, Escape closes the list. The
//! value is the text, so a person may also type something that is not suggested.

use crate::components::inputs::frame::field_props;
use crate::components::listbox::state::{shown_of, use_list_state, ListState, Outcome};
use crate::components::listbox::{option_id, Listbox, Opt};
use crate::components::Popover;
use crate::i18n::t;
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;

field_props! {
    /// What an Autocomplete is given.
    pub struct AutoProps {
        pub value: String,
        pub options: Vec<Opt>,
        pub onchange: EventHandler<String>,
        #[props(default)]
        pub placeholder: String,
    }
}

/// What a key press and typing do: open, move, take a suggestion, or change the text.
fn handlers(
    p: &AutoProps,
    st: ListState,
    take: EventHandler<usize>,
) -> (EventHandler<KeyboardEvent>, EventHandler<FormEvent>) {
    let (options, value, onchange) = (p.options.clone(), p.value.clone(), p.onchange);
    let for_keys = options.clone();
    let on_key = EventHandler::new(move |e: KeyboardEvent| {
        let shown = shown_of(&for_keys, &value);
        if !(st.open)() {
            if matches!(e.key(), Key::ArrowDown | Key::ArrowUp) {
                e.prevent_default();
                st.open_at(&for_keys, &shown, None);
            }
        } else if let Outcome::Pick(i) = st.key_open(&e, &for_keys, &shown, true) {
            take.call(i);
        }
    });
    let (mut active, mut open) = (st.active, st.open);
    let on_input = EventHandler::new(move |e: FormEvent| {
        let text = e.value();
        let found = shown_of(&options, &text);
        active.set(found.iter().copied().find(|&i| !options[i].disabled));
        open.set(!text.is_empty());
        onchange.call(text);
    });
    (on_key, on_input)
}

#[component]
pub fn Autocomplete(props: AutoProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("auto")
        } else {
            given
        }
    });
    let st = use_list_state();
    let (list, box_id) = (format!("{id}-list"), format!("{id}-box"));
    let shown = shown_of(&props.options, &props.value);
    let open = (st.open)();
    let active = open.then(|| *st.active.read()).flatten();
    let take = {
        let (options, onchange) = (props.options.clone(), props.onchange);
        EventHandler::new(move |i: usize| {
            onchange.call(options[i].label.clone());
            st.close();
        })
    };
    let (on_key, on_input) = handlers(&props, st, take);
    let label = if props.aria_label.is_empty() {
        t!("components-autocomplete-suggestions").to_string()
    } else {
        props.aria_label.clone()
    };
    let class = box_class("field-box", props.invalid, props.disabled, props.readonly);
    rsx! {
        div { id: "{box_id}", class,
            input {
                id: "{id}", class: "field-input", r#type: "text", role: "combobox", autocomplete: "off",
                placeholder: "{props.placeholder}", disabled: props.disabled, readonly: props.readonly,
                "aria-label": "{label}", "aria-autocomplete": "list", "aria-controls": "{list}",
                "aria-expanded": if open { "true" } else { "false" },
                "aria-activedescendant": active.map(|i| option_id(&list, i)),
                "aria-invalid": if props.invalid { "true" } else { "false" },
                "data-testid": "{props.testid}", value: "{props.value}",
                oninput: on_input, onkeydown: on_key, onblur: move |_| st.close(),
            }
            Popover { id: id.clone(), anchor: box_id.clone(), open: st.open, label: "{label}", match_width: true,
                take_focus: false, role: "presentation", align_start: true, testid: "{props.testid}-popover",
                Listbox { id: list.clone(), label: t!("components-autocomplete-suggestions"), options: props.options.clone(), shown, selected: vec![],
                    active: st.active, on_pick: take }
            }
        }
    }
}
