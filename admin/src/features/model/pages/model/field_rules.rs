//! The Formula option and the Rules tab of the field editor (issue #95). A formula works the value out from the other fields (the
//! server computes it on every write; the item form previews it), and a rule says what other fields' values do to this one: show or
//! hide it, require it, lock it, give it a value, or refuse the item. Each is an expression written as text, checked when the field
//! is saved.

use super::field_editor::{edit, FieldDraft};
use super::rule_condition::ConditionBuilder;
use crate::app::state::core_field;
use crate::components::{SelectField, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::items::rules::{actions, Rule};

/// Can a formula or a `set` rule give the field its value? The server refuses both on the key and on every link.
fn takes_value(d: &FieldDraft) -> bool {
    let related = Some(d.related.as_str()).filter(|r| !r.is_empty());
    core_field(d.name.trim(), &d.kind, related).is_none_or(|f| f.takes_worked_out_value())
}

/// The formula of the field, as text.
#[component]
pub fn FormulaField(draft: Signal<Option<FieldDraft>>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    if !takes_value(&d) {
        return rsx! {};
    }
    rsx! {
        TextField {
            label: t!("model-model-formula"),
            testid: "field-formula",
            value: d.formula.clone(),
            placeholder: t!("model-model-formula-example"),
            description: t!("model-model-formula-hint"),
            oninput: move |v| edit(draft, |x| x.formula = v),
        }
    }
}

/// The name and the sentence of an action in the language of the admin; an action that has no message of its own keeps the
/// English words its module gives.
fn action_words(id: &str) -> Option<(String, String)> {
    Some(match id {
        "show" => (
            t!("model-model-rule-show-label"),
            t!("model-model-rule-show-about"),
        ),
        "required" => (
            t!("model-model-rule-required-label"),
            t!("model-model-rule-required-about"),
        ),
        "readonly" => (
            t!("model-model-rule-readonly-label"),
            t!("model-model-rule-readonly-about"),
        ),
        "set" => (
            t!("model-model-rule-set-label"),
            t!("model-model-rule-set-about"),
        ),
        "valid" => (
            t!("model-model-rule-valid-label"),
            t!("model-model-rule-valid-about"),
        ),
        _ => return None,
    })
}

/// The label and the sentence of an action.
fn describe(a: &dyn actions::RuleAction) -> (String, String) {
    action_words(a.id()).unwrap_or_else(|| (a.label().to_string(), a.about().to_string()))
}

/// The actions a rule of the field can have, as the core says ([`actions::offered`]). `now` is the action the rule has, which is always
/// among them, so a rule stored before it was refused still says what it is.
fn action_choices(d: &FieldDraft, now: &str) -> Vec<&'static dyn actions::RuleAction> {
    let related = Some(d.related.as_str()).filter(|r| !r.is_empty());
    let field = core_field(d.name.trim(), &d.kind, related);
    let all = actions::shared().all().iter().copied();
    all.filter(|a| {
        a.id() == now
            || field
                .as_ref()
                .is_none_or(|f| actions::offered(f).iter().any(|o| o.id() == a.id()))
    })
    .collect()
}

/// One rule of the list: what it does, when, and the value or message the action takes.
#[component]
fn RuleRow(
    draft: Signal<Option<FieldDraft>>,
    at: usize,
    rule: Rule,
    fields: Vec<(String, String)>,
    texts: Vec<String>,
    removed: EventHandler<()>,
) -> Element {
    let action = actions::shared().get(&rule.action);
    let choices = action_choices(&draft().unwrap_or_default(), &rule.action);
    let choices = choices.iter().map(|a| (a.id().to_string(), describe(*a).0));
    let choices: Vec<(String, String)> = choices.collect();
    let gives = action.is_some_and(|a| a.needs_value());
    let says = action.is_some_and(|a| a.needs_message());
    let change = move |f: Box<dyn FnOnce(&mut Rule)>| {
        edit(draft, |x| {
            if let Some(r) = x.rules.get_mut(at) {
                f(r);
            }
        })
    };
    rsx! {
        div { class: "field-rule stack", "data-testid": "rule-{at}",
            div { class: "grid-2",
                SelectField { label: t!("model-model-rule-action"), testid: "rule-{at}-action", value: rule.action.clone(), options: choices,
                    onchange: move |v: String| change(Box::new(move |r| r.action = v)) }
            }
            ConditionBuilder { value: rule.when.clone(), fields, texts, testid: "rule-{at}-when",
                onchange: move |v: String| change(Box::new(move |r| r.when = v)) }
            if gives {
                TextField { label: t!("model-model-rule-value"), testid: "rule-{at}-value", value: rule.value.clone().unwrap_or_default(),
                    oninput: move |v: String| change(Box::new(move |r| r.value = Some(v))) }
            }
            if says {
                TextField { label: t!("model-model-rule-message"), testid: "rule-{at}-message", value: rule.message.clone().unwrap_or_default(),
                    oninput: move |v: String| change(Box::new(move |r| r.message = Some(v))) }
            }
            if let Some(a) = action { div { class: "description", "{describe(a).1}" } }
            div { class: "field-rule-foot",
                button { class: "btn btn-default", r#type: "button", "data-testid": "rule-{at}-remove",
                    onclick: move |_| { edit(draft, |x| { if at < x.rules.len() { x.rules.remove(at); } }); removed.call(()); }, {t!("model-model-rule-remove")} }
            }
        }
    }
}

/// The Rules tab: the rules of the field in order, and a button to add one.
#[component]
pub fn RulesTab(
    draft: Signal<Option<FieldDraft>>,
    fields: Vec<(String, String)>,
    texts: Vec<String>,
) -> Element {
    // A removed rule starts the rows again, so a row never keeps the simple or advanced mode of the rule that stood there before.
    let mut generation = use_signal(|| 0u32);
    let Some(d) = draft() else { return rsx! {} };
    let first = action_choices(&d, "").first().map_or("", |a| a.id());
    rsx! {
        div { class: "stack", "data-testid": "rules-tab",
            if d.rules.is_empty() { p { class: "description", {t!("model-model-rules-empty")} } }
            for (at, rule) in d.rules.iter().cloned().enumerate() {
                RuleRow { key: "{generation}-{at}", draft, at, rule, removed: move |_| generation += 1, fields: fields.clone(), texts: texts.clone() }
            }
            button { class: "btn btn-default", r#type: "button", "data-testid": "rule-add",
                onclick: move |_| edit(draft, |x| x.rules.push(Rule { action: first.into(), ..Rule::default() })), {t!("model-model-rule-add")} }
        }
    }
}

#[cfg(test)]
#[path = "field_rules_tests.rs"]
mod tests;
