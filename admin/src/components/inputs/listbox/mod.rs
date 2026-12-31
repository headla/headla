//! The list of options under a Select, a MultiSelect and an Autocomplete (WAI-ARIA Authoring
//! Practices "Listbox"): `role="listbox"`, one `role="option"` for each choice with
//! `aria-selected`, optional group headings, an icon or a colour dot in front of a label. The
//! keyboard stays on the field (`aria-activedescendant`), so the list only draws and reports the
//! option the pointer picks.

pub mod keys;
pub mod state;

use crate::components::lucide::Lucide;
use crate::i18n::t;
use crate::platform::dom::scroll_to;
use dioxus::prelude::*;

/// One choice.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Opt {
    pub value: String,
    pub label: String,
    /// The heading of the group it sits in (options of one group follow each other).
    pub group: String,
    /// A Lucide icon name shown before the label.
    pub icon: String,
    /// A colour (any CSS colour, `var(--green)` too) for a dot before the label.
    pub dot: String,
    pub disabled: bool,
    /// One line under the label: what the choice means under a radio, a dimmed second line in a list
    /// (a person's email under their name), which a search finds too.
    pub description: String,
}

impl Opt {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Opt {
        Opt {
            value: value.into(),
            label: label.into(),
            ..Opt::default()
        }
    }

    pub fn group(mut self, group: &str) -> Opt {
        self.group = group.into();
        self
    }

    pub fn icon(mut self, icon: &str) -> Opt {
        self.icon = icon.into();
        self
    }

    pub fn dot(mut self, colour: &str) -> Opt {
        self.dot = colour.into();
        self
    }

    /// The line under the label (see [`Opt::description`]).
    pub fn described(mut self, text: impl Into<String>) -> Opt {
        self.description = text.into();
        self
    }

    pub fn disabled(mut self) -> Opt {
        self.disabled = true;
        self
    }

    /// Options from (value, label) pairs.
    pub fn pairs(list: &[(String, String)]) -> Vec<Opt> {
        list.iter().map(|(v, l)| Opt::new(v, l)).collect()
    }
}

/// The id of option `i` of the list `id` (what `aria-activedescendant` names).
pub fn option_id(id: &str, i: usize) -> String {
    format!("{id}-opt-{i}")
}

/// One option of the list.
#[derive(Props, Clone, PartialEq)]
struct RowProps {
    id: String,
    index: usize,
    option: Opt,
    chosen: bool,
    multi: bool,
    active: Signal<Option<usize>>,
    on_pick: EventHandler<usize>,
}

#[component]
fn Row(props: RowProps) -> Element {
    let RowProps {
        id,
        index: i,
        option: o,
        chosen,
        multi,
        active,
        on_pick,
    } = props;
    let mut active = active;
    let class = format!(
        "lb-option{}{}{}",
        if *active.read() == Some(i) {
            " active"
        } else {
            ""
        },
        if chosen { " chosen" } else { "" },
        if o.disabled { " disabled" } else { "" }
    );
    rsx! {
        li {
            id: option_id(&id, i), class, role: "option", "data-value": "{o.value}",
            "aria-selected": if chosen { "true" } else { "false" },
            "aria-disabled": if o.disabled { "true" } else { "false" },
            // The field keeps the focus: pressing an option must not take it.
            onmousedown: move |e| e.prevent_default(),
            onmousemove: move |_| {
                if *active.peek() != Some(i) {
                    active.set(Some(i));
                }
            },
            onclick: move |_| on_pick.call(i),
            if multi { span { class: "lb-check", "aria-hidden": "true" } }
            if !o.dot.is_empty() { span { class: "lb-dot", style: "background:{o.dot}", "aria-hidden": "true" } }
            if !o.icon.is_empty() { Lucide { name: o.icon.clone(), size: 16 } }
            if o.description.is_empty() {
                span { class: "lb-label", "{o.label}" }
            } else {
                span { class: "lb-text",
                    span { class: "lb-label", "{o.label}" }
                    span { class: "lb-description", "{o.description}" }
                }
            }
        }
    }
}

/// What the keys and the pointer act on: the options shown now (indexes into `options`), which
/// is active and which are chosen.
#[derive(Props, Clone, PartialEq)]
pub struct ListProps {
    pub id: String,
    pub label: String,
    pub options: Vec<Opt>,
    pub shown: Vec<usize>,
    pub selected: Vec<String>,
    pub active: Signal<Option<usize>>,
    #[props(default)]
    pub multi: bool,
    #[props(default = t!("components-listbox-nothing-found").to_string())]
    pub empty: String,
    pub on_pick: EventHandler<usize>,
}

#[component]
pub fn Listbox(props: ListProps) -> Element {
    let list = props.id.clone();
    let active = props.active;
    use_effect(move || {
        if let Some(i) = active() {
            scroll_to(&option_id(&list, i));
        }
    });
    let mut last_group = String::new();
    rsx! {
        ul { id: "{props.id}", class: "listbox", role: "listbox", "aria-label": "{props.label}",
            "aria-multiselectable": if props.multi { "true" } else { "false" }, tabindex: "-1",
            for &i in props.shown.iter() {
                {
                    let o = props.options[i].clone();
                    let heading = (o.group != last_group && !o.group.is_empty()).then(|| o.group.clone());
                    last_group = o.group.clone();
                    rsx! {
                        Fragment { key: "{o.value}",
                            if let Some(g) = heading { li { class: "lb-group", role: "presentation", "{g}" } }
                            Row { id: props.id.clone(), index: i, chosen: props.selected.contains(&o.value), option: o,
                                multi: props.multi, active: props.active, on_pick: props.on_pick }
                        }
                    }
                }
            }
            if props.shown.is_empty() { li { class: "lb-empty", role: "presentation", "{props.empty}" } }
        }
    }
}
