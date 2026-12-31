//! Select: one choice from a list (WAI-ARIA Authoring Practices "Combobox", "Select-Only
//! Combobox" example). The field is a `role="combobox"` button that shows the chosen option; the
//! options are a `role="listbox"` in the shared popover, so no card clips it. DOM focus stays on
//! the field and `aria-activedescendant` names the option the arrow keys are on. With more than
//! [`SEARCH_FROM`] options (or when asked) the list has a search box (a combobox with list
//! autocomplete); a "clear" button empties a field that may be empty.

mod search;
mod trigger;

use crate::components::inputs::frame::field_props;
use crate::components::listbox::state::{shown_of, use_list_state, ListState, Outcome};
use crate::components::listbox::{option_id, Opt};
use crate::components::{focus, Popover};
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;
pub(crate) use search::SearchBox;
use trigger::{ClearButton, Flags, Names, Panel, Trigger};

/// Lists longer than this get a search box unless the page says otherwise.
pub const SEARCH_FROM: usize = 8;

/// Closed field: keys that open the list (and, for a field without search, type-ahead).
fn key_closed(e: &KeyboardEvent, st: ListState, options: &[Opt], at: Option<usize>, search: bool) {
    let all: Vec<usize> = (0..options.len()).collect();
    let key = e.key().to_string();
    let first = all.iter().copied().find(|&i| !options[i].disabled);
    let last = all.iter().copied().rev().find(|&i| !options[i].disabled);
    match key.as_str() {
        "ArrowDown" | "Enter" | " " => st.open_at(options, &all, at),
        "ArrowUp" | "Home" => st.open_at(options, &all, first),
        "End" => st.open_at(options, &all, last),
        k if !search
            && k.chars().count() == 1
            && !e.modifiers().ctrl()
            && !e.modifiers().meta() =>
        {
            st.open_at(options, &all, at);
            st.type_char(options, &all, k);
        }
        _ => return,
    }
    e.prevent_default();
}

field_props! {
    /// What a Select is given.
    pub struct SelectProps {
        pub value: String,
        pub options: Vec<Opt>,
        pub onchange: EventHandler<String>,
        #[props(default)]
        pub placeholder: String,
        #[props(default)]
        pub clearable: bool,
        /// Search box in the list: by default when there are more than [`SEARCH_FROM`] options.
        #[props(default)]
        pub searchable: Option<bool>,
        /// Extra class (a width, say) on the box.
        #[props(default)]
        pub class: String,
    }
}

/// The three things a person does to the field: choose an option, press a key, click.
fn handlers(
    st: ListState,
    p: &SelectProps,
    shown: &[usize],
    search: bool,
) -> (
    EventHandler<usize>,
    EventHandler<KeyboardEvent>,
    EventHandler<()>,
) {
    let at = p.options.iter().position(|o| o.value == p.value);
    let (options, shown, id, onchange) =
        (p.options.clone(), shown.to_vec(), p.id.clone(), p.onchange);
    let choose = EventHandler::new({
        let (options, id) = (options.clone(), id.clone());
        move |i: usize| {
            onchange.call(options[i].value.clone());
            st.close();
            focus(&id);
        }
    });
    let (o1, s1) = (options.clone(), shown.clone());
    let on_key = EventHandler::new(move |e: KeyboardEvent| match ((st.open)(), search) {
        (false, _) => key_closed(&e, st, &o1, at, search),
        (true, false) => {
            if let Outcome::Pick(i) = st.key_open(&e, &o1, &s1, false) {
                choose.call(i);
            }
        }
        (true, true) => {}
    });
    let closed = p.disabled || p.readonly;
    let on_click = EventHandler::new(move |()| {
        if !(st.open)() && !closed {
            st.open_at(&options, &shown, at);
        }
    });
    (choose, on_key, on_click)
}

/// What the field works out from its props before it is drawn.
struct View {
    list: String,
    at: Option<usize>,
    search: bool,
    shown: Vec<usize>,
    label: String,
}

fn view_of(p: &SelectProps, st: ListState) -> View {
    let search = p.searchable.unwrap_or(p.options.len() > SEARCH_FROM);
    let shown = if search {
        shown_of(&p.options, &st.query.read())
    } else {
        (0..p.options.len()).collect()
    };
    let label = [&p.aria_label, &p.placeholder]
        .into_iter()
        .find(|t| !t.is_empty())
        .cloned()
        .unwrap_or_default();
    View {
        list: format!("{}-list", p.id),
        at: p.options.iter().position(|o| o.value == p.value),
        search,
        shown,
        label,
    }
}

fn names_of(p: &SelectProps, list: &str) -> Names {
    Names {
        id: p.id.clone(),
        list: list.to_string(),
        testid: p.testid.clone(),
        aria_label: p.aria_label.clone(),
        placeholder: p.placeholder.clone(),
    }
}

fn flags_of(p: &SelectProps, open: bool) -> Flags {
    Flags {
        open,
        disabled: p.disabled,
        readonly: p.readonly,
        invalid: p.invalid,
    }
}

#[component]
pub fn Select(props: SelectProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("select")
        } else {
            given
        }
    });
    let props = SelectProps { id, ..props };
    let st = use_list_state();
    let v = view_of(&props, st);
    let (choose, on_key, on_click) = handlers(st, &props, &v.shown, v.search);
    let active = (st.open)()
        .then(|| *st.active.read())
        .flatten()
        .filter(|_| !v.search);
    let (id, box_id) = (props.id.clone(), format!("{}-box", props.id));
    let (names, flags) = (names_of(&props, &v.list), flags_of(&props, (st.open)()));
    let (disabled, readonly) = (props.disabled, props.readonly);
    let class = box_class(
        &format!("select-box {}", props.class),
        props.invalid,
        disabled,
        readonly,
    );
    rsx! {
        div { id: "{box_id}", class,
            Trigger { names, flags, value: props.value.clone(), shown: v.at.map(|i| props.options[i].clone()),
                active: active.map(|i| option_id(&v.list, i)), on_key, on_click }
            if props.clearable && v.at.is_some() && !disabled && !readonly {
                ClearButton { testid: props.testid.clone(), onclear: move |()| props.onchange.call(String::new()) }
            }
            Popover { id: id.clone(), anchor: box_id.clone(), open: st.open, label: v.label.clone(), match_width: true,
                take_focus: v.search, first: "input", role: if v.search { "dialog" } else { "presentation" },
                align_start: true, testid: "{props.testid}-popover",
                Panel { list: v.list.clone(), label: v.label.clone(), options: props.options.clone(), shown: v.shown.clone(),
                    selected: vec![props.value.clone()], search: v.search, st, on_pick: choose } }
        }
    }
}
