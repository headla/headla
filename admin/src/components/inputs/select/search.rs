//! The search box of a long Select: a text field that filters the options as a person types
//! (a combobox with list autocomplete). It holds the focus while the list is open; the arrow keys
//! move the active option, Enter chooses it, Escape closes the list.

use crate::components::icons;
use crate::components::listbox::state::{shown_of, ListState, Outcome};
use crate::components::listbox::{option_id, Listbox, Opt};
use crate::i18n::t;
use dioxus::prelude::*;

/// What a search box is given.
#[derive(Props, Clone, PartialEq)]
pub struct SearchProps {
    pub id: String,
    pub options: Vec<Opt>,
    pub st: ListState,
    pub on_pick: EventHandler<usize>,
    #[props(default)]
    pub selected: Vec<String>,
    #[props(default)]
    pub multi: bool,
    /// Backspace in an empty search (a MultiSelect takes its last chip out).
    #[props(default)]
    pub on_empty_backspace: EventHandler<()>,
    /// What the list says when it has nothing to show.
    #[props(default = t!("components-listbox-nothing-found").to_string())]
    pub empty: String,
}

/// What typing and key presses in the search field do.
fn handlers(p: &SearchProps) -> (EventHandler<KeyboardEvent>, EventHandler<FormEvent>) {
    let (st, options, multi) = (p.st, p.options.clone(), p.multi);
    let (on_pick, on_back) = (p.on_pick, p.on_empty_backspace);
    let (mut query, mut active) = (st.query, st.active);
    let for_keys = options.clone();
    let on_key = EventHandler::new(move |e: KeyboardEvent| {
        let shown = shown_of(&for_keys, &query.peek());
        if multi && e.key() == Key::Tab {
            st.close();
        } else if e.key() == Key::Backspace && query.peek().is_empty() {
            on_back.call(());
        } else if let Outcome::Pick(i) = st.key_open(&e, &for_keys, &shown, true) {
            on_pick.call(i);
        }
    });
    let on_input = EventHandler::new(move |e: FormEvent| {
        query.set(e.value());
        let found = shown_of(&options, &e.value());
        active.set(found.iter().copied().find(|&i| !options[i].disabled));
    });
    (on_key, on_input)
}

#[component]
pub fn SearchBox(props: SearchProps) -> Element {
    let (on_key, on_input) = handlers(&props);
    let SearchProps {
        id,
        options,
        st,
        on_pick,
        selected,
        multi,
        empty,
        ..
    } = props;
    let shown = shown_of(&options, &st.query.read());
    let current = *st.active.read();
    rsx! {
        div { class: "lb-search input-icon",
            {icons::icon("search", 16)}
            input {
                class: "input", r#type: "text", role: "combobox", autocomplete: "off", placeholder: t!("components-select-search"),
                "aria-label": t!("components-select-search"), "aria-expanded": "true", "aria-controls": "{id}", "aria-autocomplete": "list",
                "aria-activedescendant": current.map(|i| option_id(&id, i)),
                "data-testid": "{id}-search",
                value: "{st.query}",
                oninput: on_input,
                onkeydown: on_key,
            }
        }
        Listbox { id: id.clone(), label: t!("common-options"), options, shown, selected, active: st.active, multi, empty, on_pick }
    }
}
