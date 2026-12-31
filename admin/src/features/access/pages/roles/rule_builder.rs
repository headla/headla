//! The rule builder of the side panel (issue #106): the line "All conditions must match" above one row for each condition, [field] [condition]
//! [value] [remove], and a button that adds a row. The value box offers "the signed-in person". The rows are `rule::Cond`s; the panel turns
//! them into the filter of a row policy.

use super::person_fit::blocked;
use super::rule::{me_words, Cond, Op, Val};
use crate::components::{icons, Autocomplete, Opt, Select};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The rows with one of them changed.
fn changed(rows: &[Cond], at: usize, change: impl FnOnce(&mut Cond)) -> Vec<Cond> {
    let mut rows = rows.to_vec();
    if let Some(row) = rows.get_mut(at) {
        change(row);
    }
    rows
}

/// The fields to choose from: the collection's, and the one a saved rule names even when the collection no longer has it.
fn field_options(fields: &[String], current: &str, labels: &[(String, String)]) -> Vec<Opt> {
    let shown = |key: &str| {
        labels
            .iter()
            .find(|(k, _)| k == key)
            .map_or_else(|| key.to_string(), |(_, l)| l.clone())
    };
    let mut all: Vec<Opt> = fields
        .iter()
        .map(|f| Opt::new(f.clone(), shown(f)))
        .collect();
    if !current.is_empty() && !fields.iter().any(|f| f == current) {
        all.push(Opt::new(current, current));
    }
    all
}

/// The choices of a field that has fixed ones, when the row asks for a value that is one of them (is, is not): the value is then picked,
/// not typed. Other words (contains, before, after) and fields without choices take text.
fn choices_for<'a>(choices: &'a [(String, Vec<Opt>)], field: &str, op: Op) -> Option<&'a Vec<Opt>> {
    if !matches!(op, Op::Is | Op::IsNot) {
        return None;
    }
    choices.iter().find(|(f, _)| f == field).map(|(_, o)| o)
}

/// What the value box offers beside the words typed: "the signed-in person", unless the field cannot hold a person (issue #1343).
fn value_options(
    me: &str,
    unfit: &[(String, String)],
    contains_only: &[String],
    field: &str,
    op: Op,
) -> Vec<Opt> {
    if blocked(unfit, contains_only, field, op).is_some() {
        vec![]
    } else {
        vec![Opt::new(me, me)]
    }
}

/// The words under a row that compares a field with the signed-in person where it cannot hold one.
fn row_note<'a>(
    unfit: &'a [(String, String)],
    contains_only: &[String],
    row: &Cond,
) -> Option<&'a str> {
    (row.value == Val::Me && row.op.needs_value())
        .then(|| blocked(unfit, contains_only, &row.field, row.op))
        .flatten()
}

/// The name of the button that takes condition `at` out: the field it is on (by its label), or its number while no field is chosen.
fn remove_label(labels: &[(String, String)], field: &str, at: usize) -> String {
    if field.is_empty() {
        return t!("access-rule-remove-numbered", n = at + 1).to_string();
    }
    let shown = labels
        .iter()
        .find(|(f, _)| f == field)
        .map_or(field, |(_, l)| l.as_str());
    t!("access-rule-remove", field = isolate(shown)).to_string()
}

#[component]
fn RuleRow(
    at: usize,
    rows: Vec<Cond>,
    fields: Vec<String>,
    labels: Vec<(String, String)>,
    choices: Vec<(String, Vec<Opt>)>,
    unfit: Vec<(String, String)>,
    contains_only: Vec<String>,
    testid: String,
    onchange: EventHandler<Vec<Cond>>,
) -> Element {
    let row = rows[at].clone();
    let me = me_words();
    let shown = match &row.value {
        Val::Me => me.clone(),
        Val::Text(s) => s.clone(),
    };
    let (for_field, for_op, for_value, for_remove) =
        (rows.clone(), rows.clone(), rows.clone(), rows.clone());
    let me_for_value = me.clone();
    let options = value_options(&me, &unfit, &contains_only, &row.field, row.op);
    let note = row_note(&unfit, &contains_only, &row).map(str::to_string);
    rsx! {
        div { class: "rule-row", "data-testid": "{testid}-row-{at}",
            Select {
                value: row.field.clone(), options: field_options(&fields, &row.field, &labels), class: "sm",
                aria_label: t!("access-rule-field"), testid: "{testid}-field-{at}",
                onchange: move |v: String| onchange.call(changed(&for_field, at, |r| r.field = v)),
            }
            Select {
                value: row.op.key().to_string(),
                options: Op::ALL.iter().map(|o| Opt::new(o.key(), o.label())).collect::<Vec<_>>(), class: "sm",
                aria_label: t!("access-rule-condition"), testid: "{testid}-op-{at}", searchable: false,
                onchange: move |k: String| {
                    if let Some(op) = Op::from_key(&k) {
                        onchange.call(changed(&for_op, at, |r| r.op = op));
                    }
                },
            }
            if let (true, Some(list)) = (row.op.needs_value(), choices_for(&choices, &row.field, row.op)) {
                Select {
                    value: shown.clone(), options: list.clone(), class: "sm", searchable: false, placeholder: t!("access-rule-pick-short"),
                    aria_label: t!("access-rule-value"), testid: "{testid}-value-{at}",
                    onchange: move |text: String| onchange.call(changed(&for_value, at, |r| r.value = Val::Text(text))),
                }
            } else if row.op.needs_value() {
                Autocomplete {
                    value: shown, options,
                    aria_label: t!("access-rule-value"), placeholder: t!("access-rule-value"), testid: "{testid}-value-{at}",
                    onchange: move |text: String| {
                        let value = if text == me_for_value { Val::Me } else { Val::Text(text) };
                        onchange.call(changed(&for_value, at, |r| r.value = value));
                    },
                }
            } else {
                div {}
            }
            button {
                class: "btn btn-default icon-btn rule-remove", r#type: "button",
                "aria-label": remove_label(&labels, &row.field, at), "data-testid": "{testid}-remove-{at}",
                onclick: move |_| {
                    let mut left = for_remove.clone();
                    left.remove(at);
                    onchange.call(left);
                },
                {icons::icon("trash", 16)}
            }
        }
        if let Some(words) = note {
            p { class: "rule-hint rule-misfit", role: "alert", "data-testid": "{testid}-misfit-{at}", "{words}" }
        }
    }
}

/// The rows of a rule, with "+ Add condition" and the note that all must match.
#[component]
pub fn RuleBuilder(
    rows: Vec<Cond>,
    fields: Vec<String>,
    #[props(default)] labels: Vec<(String, String)>,
    #[props(default)] choices: Vec<(String, Vec<Opt>)>,
    /// What is missing, in words ("Pick a status to finish this rule."), shown under the rows while a row has no value.
    #[props(default)]
    hint: String,
    /// The fields that cannot hold the signed-in person, with the words that say so (issue #1343).
    #[props(default)]
    unfit: Vec<(String, String)>,
    /// The fields of `unfit` that take the signed-in person with the condition "contains".
    #[props(default)]
    contains_only: Vec<String>,
    testid: String,
    onchange: EventHandler<Vec<Cond>>,
) -> Element {
    let waiting = !hint.is_empty() && super::rule::missing(&rows).is_some();
    let (for_add, start) = (rows.clone(), Cond::start(&fields));
    rsx! {
        div { class: "rule-builder", "data-testid": "{testid}",
            // The group says how its conditions are joined, above them, once there are two.
            if rows.len() > 1 { span { class: "label rule-group-label", {t!("access-rule-all-match")} } }
            for at in 0..rows.len() {
                RuleRow { key: "{at}", at, rows: rows.clone(), fields: fields.clone(), labels: labels.clone(), choices: choices.clone(), unfit: unfit.clone(), contains_only: contains_only.clone(), testid: testid.clone(), onchange }
            }
            if waiting { p { class: "rule-hint", role: "status", "data-testid": "{testid}-hint", "{hint}" } }
            button {
                class: "btn btn-default btn-sm rule-add", r#type: "button", "data-testid": "{testid}-add",
                onclick: move |_| {
                    let mut more = for_add.clone();
                    more.push(start.clone());
                    onchange.call(more);
                },
                {icons::icon("plus", 14)}
                {t!("access-rule-add")}
            }
        }
    }
}

#[cfg(test)]
#[path = "rule_builder_tests.rs"]
mod tests;
