//! The chips of the active filters (issue #40, and #339): each reads in the words of the field ("Status is Draft"), a click on it edits the
//! filter, and its cross removes it. Alternatives (OR) of one field are one chip ("Status is Draft or Archived"); the chips are joined with
//! "and" between them; "Clear all" takes every filter away.

use super::conditions::{class_of, conditions, shape_of, values_on, Class, Shape};
use super::filters::{Filter, LAST_DAYS};
use super::View;
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::components::icons;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use std::collections::HashMap;

/// The (id, label) choices of each relation field, by the key of the field.
pub type Relations = HashMap<String, Vec<(String, String)>>;

/// How one value reads: words typed in quotes, a choice in words, yes or no, a linked item by its label.
fn value_text(f: &FieldInfo, class: Class, v: &str, relations: &Relations) -> String {
    match class {
        Class::Text => format!("“{v}”"),
        Class::Choice => f.value_text(v),
        Class::Bool if v == "true" => t!("items-filter-yes"),
        Class::Bool => t!("items-filter-no"),
        Class::Relation(_) => relations
            .get(&f.field)
            .and_then(|list| list.iter().find(|(id, _)| id == v))
            .map_or_else(|| v.to_string(), |(_, label)| label.clone()),
        Class::Number | Class::Date => v.to_string(),
    }
}

/// How a condition reads: its words, else the label of the operator in the language (a filter that came in the address).
fn condition_text(class: Class, op: &str) -> String {
    conditions(class)
        .iter()
        .find(|c| c.op == op)
        .map(|c| c.label())
        .unwrap_or_else(|| headla_core::i18n::builtin::operator_label(&crate::i18n::language(), op))
}

/// The label of a date field in a sentence about days: "Published On" is "Published" ("Published in the last 7 days"), "Created At" is "Created".
fn date_phrase(label: &str) -> String {
    let mut words: Vec<&str> = label.split_whitespace().collect();
    if words.len() > 1
        && words
            .last()
            .is_some_and(|w| ["on", "at", "date"].contains(&w.to_lowercase().as_str()))
    {
        words.pop();
    }
    words.join(" ")
}

/// The values of a filter as they read.
fn values_text(filter: &Filter, f: &FieldInfo, class: Class, relations: &Relations) -> Vec<String> {
    values_on(filter, f)
        .iter()
        .map(|v| value_text(f, class, v, relations))
        .collect()
}

/// The values set apart from the words around them, for a sentence.
fn set_apart(values: &[String]) -> Vec<String> {
    values.iter().map(|v| isolate(v)).collect()
}

/// A number or a day said the short way: "Views under 50", "Published before 2026-11-01", "Views from 1 to 9"; None for the rest.
fn short_phrase(class: Class, op: &str, field: &str, values: &[String]) -> Option<String> {
    let (field, value) = (
        field.to_string(),
        values.first().cloned().unwrap_or_default(),
    );
    match (class, op) {
        (Class::Number, "_lt") => Some(t!("items-filter-chip-under", field = field, value = value)),
        (Class::Number, "_gt") => Some(t!("items-filter-chip-over", field = field, value = value)),
        (Class::Number, "_eq") => {
            Some(t!("items-filter-chip-equals", field = field, value = value))
        }
        (Class::Number, "_neq") => Some(t!(
            "items-filter-chip-differs",
            field = field,
            value = value
        )),
        (Class::Date, "_lt") => Some(t!("items-filter-chip-before", field = field, value = value)),
        (Class::Date, "_gt") => Some(t!("items-filter-chip-after", field = field, value = value)),
        (_, "_between") => Some(t!(
            "items-filter-chip-range",
            field = field,
            from = value,
            to = values.get(1).cloned().unwrap_or_default()
        )),
        _ => None,
    }
}

/// How a filter reads in its chip: `Status is Draft`, `Views is between 1 and 9`, `Published in the last 7 days`.
pub fn chip_text(filter: &Filter, info: &CollectionInfo, relations: &Relations) -> String {
    let Some(f) = info.fields.iter().find(|f| f.field == filter.field) else {
        return filter.field.clone();
    };
    let class = class_of(f);
    let values = values_text(filter, f, class, relations);
    if filter.op == LAST_DAYS {
        return t!(
            "items-filter-chip-last-days",
            field = isolate(&date_phrase(&f.title())),
            days = values.join("")
        );
    }
    // A number or a day is said the short way: "Views under 50", "Published before 2026-11-01", "Views from 1 to 9".
    let values = set_apart(&values);
    let field = isolate(&if class == Class::Date {
        date_phrase(&f.title())
    } else {
        f.title()
    });
    let short = short_phrase(class, &filter.op, &field, &values);
    if let Some(words) = short {
        return words;
    }
    let condition = condition_text(class, &filter.op);
    let said = match shape_of(&filter.op) {
        Shape::None => String::new(),
        Shape::Two | Shape::One | Shape::Many => values.join(", "),
    };
    format!("{} {condition} {said}", isolate(&f.title()))
        .trim()
        .to_string()
}

/// How a unit of the row reads: one filter as it is; alternatives of one field and one condition share the words ("Status is Draft or Archived");
/// other alternatives are each in full, with "or" between.
pub fn unit_text(
    filters: &[Filter],
    unit: &[usize],
    info: &CollectionInfo,
    relations: &Relations,
) -> String {
    let members: Vec<&Filter> = unit.iter().filter_map(|i| filters.get(*i)).collect();
    let or = format!(" {} ", t!("items-filter-or"));
    let first = members.first();
    let same = first.is_some_and(|a| {
        members.len() > 1
            && members.iter().all(|m| m.field == a.field && m.op == a.op)
            && shape_of(&a.op) == Shape::One
            && a.op != LAST_DAYS
    });
    match (same, first) {
        (true, Some(a)) => {
            let Some(f) = info.fields.iter().find(|f| f.field == a.field) else {
                return a.field.clone();
            };
            let class = class_of(f);
            let values: Vec<String> = members
                .iter()
                .flat_map(|m| set_apart(&values_text(m, f, class, relations)))
                .collect();
            format!(
                "{} {} {}",
                isolate(&f.title()),
                condition_text(class, &a.op),
                values.join(&or)
            )
        }
        _ => members
            .iter()
            .map(|m| chip_text(m, info, relations))
            .collect::<Vec<_>>()
            .join(&or),
    }
}

/// One chip: its words (a click edits the first filter of it) and the cross that removes all of it.
#[component]
fn Chip(unit: Vec<usize>, words: String, view: View, on_edit: EventHandler<usize>) -> Element {
    let View {
        mut filters,
        mut page,
        ..
    } = view;
    let first = unit.first().copied().unwrap_or(0);
    rsx! {
        span { class: "chip", "data-testid": "filter-chip",
            button { class: "chip-label", r#type: "button", "data-testid": "filter-chip-edit",
                title: t!("items-filter-edit-this"), onclick: move |_| on_edit.call(first), "{words}" }
            button { class: "chip-x icon-tip", r#type: "button", "data-testid": "filter-chip-remove",
                "aria-label": t!("items-filter-remove", filter = isolate(&words)),
                onclick: move |_| {
                    let mut at = 0;
                    filters.write().retain(|_| { at += 1; !unit.contains(&(at - 1)) });
                    page.set(1);
                },
                {icons::icon("x", 14)} }
        }
    }
}

/// The indexes of the filters that make one unit of the row: a condition of its own, or all the alternatives of a group (shown at the place of
/// the first of them).
pub fn units(filters: &[Filter]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    let mut seen: Vec<u8> = vec![];
    for (i, f) in filters.iter().enumerate() {
        if f.or == 0 {
            out.push(vec![i]);
        } else if !seen.contains(&f.or) {
            seen.push(f.or);
            out.push(
                filters
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| g.or == f.or)
                    .map(|(j, _)| j)
                    .collect(),
            );
        }
    }
    out
}

#[component]
pub fn FilterChips(
    view: View,
    info: CollectionInfo,
    relations: Relations,
    on_edit: EventHandler<usize>,
) -> Element {
    let View {
        mut filters,
        mut page,
        ..
    } = view;
    let all = filters();
    if all.is_empty() {
        return rsx! {};
    }
    let all_units = units(&all);
    let last = all_units.len().saturating_sub(1);
    rsx! {
        div { id: "filter-chips", class: "filter-chips", "data-testid": "filter-chips",
            for (n, unit) in all_units.into_iter().enumerate() {
                // A chip and the "and" after it are one unit of the row: they wrap together, so every line of chips starts with a chip.
                span { key: "{unit[0]}", class: "chip-unit",
                    Chip { words: unit_text(&all, &unit, &info, &relations), unit: unit.clone(), view, on_edit }
                    if n < last { span { class: "chip-and", {t!("items-filter-and")} } }
                }
            }
            button { class: "btn btn-default btn-sm filter-clear", r#type: "button", "data-testid": "filter-clear",
                onclick: move |_| { filters.write().clear(); page.set(1); },
                {icons::icon("x", 14)} {t!("items-filter-clear-all")} }
        }
    }
}

#[cfg(test)]
#[path = "chips_tests.rs"]
mod tests;
