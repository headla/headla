//! The value of a condition in the filter builder (issue #40), typed with the input that fits the field: a date picker for days, a list for
//! choices, yes or no and linked items (several at once for "is any of"), a box for words and numbers. Enter in a box adds the filter.

use super::conditions::{shape_of, Class, Shape};
use super::filters::LAST_DAYS;
use crate::components::{DateInput, MultiSelect, Opt, Select};
use crate::i18n::t;
use dioxus::prelude::*;

/// The values with the one at `at` put in place (the list grows as needed).
fn with(values: &[String], at: usize, v: String) -> Vec<String> {
    let mut out = values.to_vec();
    out.resize(out.len().max(at + 1), String::new());
    out[at] = v;
    out
}

/// A box for words or a number; Enter adds the filter.
#[component]
fn Typed(
    values: Signal<Vec<String>>,
    at: usize,
    testid: String,
    label: String,
    numeric: bool,
    on_enter: EventHandler<()>,
    /// What the empty box says ("From").
    #[props(default)]
    hint: String,
) -> Element {
    let mut values = values;
    let value = values.read().get(at).cloned().unwrap_or_default();
    rsx! {
        input { class: "input", r#type: "text", inputmode: if numeric { "decimal" } else { "text" }, "data-testid": "{testid}",
            "aria-label": "{label}", placeholder: "{hint}", value: "{value}",
            oninput: move |e| { let now = with(&values.read(), at, e.value()); values.set(now); },
            onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); on_enter.call(()); } }
    }
}

/// A day, picked in the calendar or typed.
#[component]
fn Day(values: Signal<Vec<String>>, at: usize, testid: String, label: String) -> Element {
    let mut values = values;
    let value = values.read().get(at).cloned().unwrap_or_default();
    rsx! {
        DateInput { value, aria_label: label, testid,
            onchange: move |d: String| { let now = with(&values.read(), at, d); values.set(now); } }
    }
}

/// A box (or two, or a list) for the values of a condition: what the class of the field and the condition ask for.
#[component]
pub fn ValueInput(
    class: Class,
    op: String,
    values: Signal<Vec<String>>,
    /// The choices of a choice field, a yes or no, or a relation: (value, label).
    options: Vec<(String, String)>,
    on_enter: EventHandler<()>,
) -> Element {
    let mut values = values;
    let list = Opt::pairs(&options);
    let value = t!("items-content-value");
    match (shape_of(&op), class) {
        (Shape::None, _) => rsx! {},
        (Shape::Many, _) => rsx! {
            MultiSelect { value: values.read().clone(), options: list, aria_label: value, testid: "filter-value",
                onchange: move |v: Vec<String>| values.set(v) }
        },
        (Shape::Two, Class::Date) => rsx! {
            div { class: "filter-pair",
                Day { values, at: 0, testid: "filter-value", label: t!("items-filter-from") }
                span { class: "dimmed", {t!("items-filter-and")} }
                Day { values, at: 1, testid: "filter-value-2", label: t!("items-filter-to") }
            }
        },
        (Shape::Two, _) => rsx! {
            div { class: "filter-pair",
                Typed { values, at: 0, testid: "filter-value", label: t!("items-filter-from"), hint: t!("items-filter-from-hint"), numeric: true, on_enter }
                span { class: "dimmed", {t!("items-filter-and")} }
                Typed { values, at: 1, testid: "filter-value-2", label: t!("items-filter-to"), hint: t!("items-filter-to-hint"), numeric: true, on_enter }
            }
        },
        (Shape::One, Class::Choice | Class::Relation(_) | Class::Bool) => rsx! {
            Select { value: values.read().first().cloned().unwrap_or_default(), options: list, aria_label: value, testid: "filter-value",
                placeholder: t!("items-filter-pick"), onchange: move |v: String| values.set(vec![v]) }
        },
        (Shape::One, Class::Date) if op == LAST_DAYS => rsx! {
            div { class: "filter-pair",
                Typed { values, at: 0, testid: "filter-value", label: t!("items-filter-days"), numeric: true, on_enter }
                span { class: "dimmed", {t!("items-filter-days")} }
            }
        },
        (Shape::One, Class::Date) => {
            rsx! { Day { values, at: 0, testid: "filter-value", label: value } }
        }
        (Shape::One, class) => rsx! {
            Typed { values, at: 0, testid: "filter-value", label: value, numeric: class == Class::Number, on_enter }
        },
    }
}
