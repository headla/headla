//! The filter panel (issue #40): the Filter button opens it; a person picks a field, then a condition that fits the field, then a value in the
//! input of the field, and adds it. A condition can be an alternative to the one before it (OR). Add waits until the value is right for the kind
//! of field; Enter in a value box adds. Editing a chip opens the panel on that filter.

use super::chips::{units, Relations};
use super::conditions::{
    class_of, conditions, filterable, first_field, is_valid, shape_of, values_on, Class, Shape,
};
use super::filters::{too_long, Filter};
use super::value::ValueInput;
use super::View;
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::components::{icons, Opt, Popover, PopoverButton, SegmentedControl, Select};
use crate::i18n::t;
use dioxus::prelude::*;

/// The choices of a field's value: its words, yes or no, or the items it links to.
fn value_options(f: &FieldInfo, class: Class, relations: &Relations) -> Vec<(String, String)> {
    match class {
        Class::Choice => f
            .choices
            .iter()
            .map(|c| (c.clone(), f.value_text(c)))
            .collect(),
        Class::Bool => vec![
            ("true".into(), t!("items-filter-yes")),
            ("false".into(), t!("items-filter-no")),
        ],
        Class::Relation(_) => relations.get(&f.field).cloned().unwrap_or_default(),
        Class::Text | Class::Number | Class::Date => vec![],
    }
}

/// The group a new alternative joins: that of the last condition, which then becomes a group of its own if it was alone.
fn join_last(filters: &mut [Filter]) -> u8 {
    let Some(last) = filters.last().map(|f| f.or) else {
        return 0;
    };
    if last != 0 {
        return last;
    }
    let id = filters.iter().map(|f| f.or).max().unwrap_or(0) + 1;
    if let Some(f) = filters.last_mut() {
        f.or = id;
    }
    id
}

/// The filters with the one being typed added (or put in place of the one being edited).
fn added(filters: &mut Vec<Filter>, editing: Option<usize>, mut filter: Filter, alternative: bool) {
    match editing.filter(|i| *i < filters.len()) {
        Some(i) => {
            filter.or = filters[i].or;
            filters[i] = filter;
        }
        None => {
            if alternative {
                filter.or = join_last(filters);
            }
            filters.push(filter);
        }
    }
}

#[component]
pub fn FilterPanel(
    info: CollectionInfo,
    view: View,
    relations: Relations,
    open: Signal<bool>,
    editing: Signal<Option<usize>>,
) -> Element {
    let View {
        mut filters,
        mut page,
        ..
    } = view;
    let (mut open, mut editing) = (open, editing);
    let fields = filterable(&info);
    let start = first_field(&info)
        .or(fields.first().copied())
        .map(|f| f.field.clone())
        .unwrap_or_default();
    let mut field = use_signal(move || start);
    let mut op = use_signal(String::new);
    let mut values = use_signal(Vec::<String>::new);
    let mut alternative = use_signal(|| false);
    let chosen = fields
        .iter()
        .find(|f| f.field == field())
        .copied()
        .cloned()
        .unwrap_or_default();
    let class = class_of(&chosen);
    // A field's first condition starts a new filter on it; a condition the field does not have gives way to the first.
    let first_op = conditions(class).first().map_or("", |c| c.op);
    let op_now = move || {
        let wanted = op();
        if conditions(class).iter().any(|c| c.op == wanted) {
            wanted
        } else {
            first_op.to_string()
        }
    };
    // A heading's "Filter by this column" opens the panel on a new condition for that field (issue #513).
    let mut pick = view.pick;
    use_effect(move || {
        if let Some(wanted) = pick() {
            field.set(wanted);
            op.set(String::new());
            values.set(vec![]);
            editing.set(None);
            open.set(true);
            pick.set(None);
        }
    });
    // The panel opened on a chip shows that filter, its values as the choices name them.
    let named = info.clone();
    use_effect(move || {
        if let Some(f) = editing().and_then(|i| filters.peek().get(i).cloned()) {
            let on = named.fields.iter().find(|i| i.field == f.field);
            values.set(on.map_or_else(|| f.values(), |on| values_on(&f, on)));
            field.set(f.field);
            op.set(f.op);
        }
    });
    // The filters as Add would leave them.
    let with_this = move || {
        let mut all = filters();
        let filter = Filter::of(&field(), &op_now(), &values(), 0);
        added(&mut all, editing(), filter, alternative());
        all
    };
    let mut add = {
        let fits = move || is_valid(class, &op_now(), &values());
        move |()| {
            let all = with_this();
            if !fits() || too_long(&all) {
                return;
            }
            filters.set(all);
            page.set(1);
            values.set(vec![]);
            editing.set(None);
            alternative.set(false);
        }
    };
    let current = op_now();
    let valid = is_valid(class, &current, &values());
    // More than one request may carry (issue #1861): the panel says so, and the filters stay as they are.
    let refused = valid && too_long(&with_this());
    let field_options: Vec<Opt> = fields
        .iter()
        .map(|f| Opt::new(&f.field, f.title()))
        .collect();
    let condition_options: Vec<Opt> = conditions(class)
        .iter()
        .map(|c| Opt::new(c.op, c.label()))
        .collect();
    let options = value_options(&chosen, class, &relations);
    let alone = filters.read().is_empty() || editing().is_some();
    let count = units(&filters.read()).len();
    let join_value = if alternative() && !alone { "or" } else { "and" }.to_string();
    let join = vec![
        Opt::new("and", t!("items-filter-join-and")),
        Opt::new("or", t!("items-filter-join-or")),
    ];
    rsx! {
        // Below the chips when there are some (so the filters stay in view), else under the Filter button; placed again when a chip is added.
        Popover { key: "{count}", id: "filter-panel", anchor: "filter-chips filter-panel", open, label: t!("items-filter-add-title"), testid: "filter-panel-box", align_start: true, width: Some(360.0),
            div { class: "filter-panel",
                div { class: "field",
                    label { class: "label", r#for: "filter-field", {t!("common-field")} }
                    Select { id: "filter-field", value: field(), options: field_options, testid: "filter-field", searchable: false,
                        onchange: move |v: String| { field.set(v); op.set(String::new()); values.set(vec![]); } }
                }
                div { class: "field",
                    label { class: "label", r#for: "filter-op", {t!("items-filter-condition")} }
                    Select { id: "filter-op", value: current.clone(), options: condition_options, testid: "filter-op", searchable: false,
                        onchange: move |v: String| { values.set(vec![]); op.set(v); } }
                }
                if shape_of(&current) != Shape::None {
                    div { class: "field",
                        label { class: "label", {t!("items-content-value")} }
                        ValueInput { class, op: current.clone(), values, options, on_enter: add }
                    }
                }
                // How this condition joins the one before it: both must hold (and), or either (or, an alternative). Only when there is one before it.
                if !alone {
                    div { class: "field",
                        span { class: "label", {t!("items-filter-join")} }
                        SegmentedControl { label: t!("items-filter-join"), options: join, value: join_value,
                            testid: "filter-join", onchange: move |v: String| alternative.set(v == "or") }
                    }
                }
                if refused {
                    p { class: "field-error", role: "alert", "data-testid": "filter-too-long", {t!("items-filter-too-long")} }
                }
                div { class: "filter-actions",
                    // The one main action is Add (first in the order of the keys, drawn at the end); the other button leaves.
                    button { class: "btn btn-filled btn-sm", r#type: "button", "data-testid": "filter-add", disabled: !valid || refused,
                        onclick: move |_| add(()),
                        if editing().is_some() { {t!("items-filter-save")} } else { {t!("items-content-add-filter")} } }
                    button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "filter-done",
                        onclick: move |_| { editing.set(None); open.set(false); },
                        {t!("common-cancel")} }
                }
            }
        }
        PopoverButton { id: "filter-panel", open, label: if count > 0 { format!("{} · {count}", t!("items-content-filter")) } else { t!("items-content-filter") },
            class: if count > 0 { "btn btn-default btn-sm filter-toggle has-count" } else { "btn btn-default btn-sm filter-toggle" }, testid: "filter-toggle",
            {icons::icon("funnel", 16)}
            span { class: "btn-label", {t!("items-content-filter")} }
            if count > 0 { span { class: "filter-count", "data-testid": "filter-count", span { "aria-hidden": "true", "·" } span { "{count}" } } }
        }
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
