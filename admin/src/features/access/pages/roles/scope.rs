//! Which items a question of the side panel is about (issue #106): all of them, those the person owns, those that match a rule (rows of
//! the rule builder), or a filter written some other way, which stays as text. A scope becomes the filter of a row policy and back.
//! Who owns an item is picked in `owner` (issues #245, #432). Pure logic, so it is unit-tested.

use super::rule::{self, Cond, Op, Val};
use crate::i18n::{isolate, t};
use serde_json::{json, Value};

/// Which items a question is about.
#[derive(Clone, PartialEq, Debug)]
pub enum Scope {
    All,
    /// The items whose owner field (a field, or a path into a linked item) holds the id of the person who asks; "" is not chosen yet.
    Own(String),
    /// The items that match every row of the rule builder.
    Rule(Vec<Cond>),
    /// A filter the builder cannot show, as JSON text.
    Custom(String),
}

/// The filter that says a field (or a path into a related item, `author.user_id`) holds the id of the person who asks.
pub fn own_rule(field: &str) -> Value {
    rule::nested(field, json!({ "_eq": { "_fn": "auth.uid" } }))
}

/// What a saved filter says: nothing (all), "this field is mine" (own), rows of the builder, or a filter of its own.
pub fn scope_of(expr: &Option<Value>) -> Scope {
    let Some(v) = expr.as_ref().filter(|v| !v.is_null()) else {
        return Scope::All;
    };
    match rule::parse(v) {
        Some(rows) => match rows.as_slice() {
            [Cond {
                field,
                op: Op::Is,
                value: Val::Me,
            }] => Scope::Own(field.clone()),
            _ => Scope::Rule(rows),
        },
        None => Scope::Custom(serde_json::to_string_pretty(v).unwrap_or_default()),
    }
}

/// The filter a scope stands for (null for all); what is wrong is the message of the field.
pub fn filter_of(scope: &Scope, label: &str) -> Result<Value, String> {
    match scope {
        Scope::All => Ok(Value::Null),
        Scope::Own(field) if field.trim().is_empty() => Err(t!("access-panel-choose-owner-field")),
        Scope::Own(field) => Ok(own_rule(field.trim())),
        Scope::Rule(rows) => rule::to_filter(rows),
        Scope::Custom(text) if text.trim().is_empty() => {
            Err(t!("access-panel-write-the-rule", label = label))
        }
        // A filter written as JSON (a saved one the rows cannot show) is kept as it is when it is an object; the message names the
        // rule and what is wrong with it (issue #432).
        Scope::Custom(text) => match serde_json::from_str::<Value>(text) {
            Ok(v) if v.is_object() => Ok(v),
            Ok(_) => Err(t!(
                "access-panel-rule-unclear",
                label = label,
                e = isolate(&t!("access-panel-rule-not-object"))
            )),
            Err(e) => Err(t!(
                "access-panel-rule-unclear",
                label = label,
                e = isolate(&e.to_string())
            )),
        },
    }
}

/// Does the question "which items" apply to the privilege (an insert has no item yet)?
pub fn asks_items(privilege: &str) -> bool {
    privilege != "insert"
}

/// Does the question "which fields" apply (a delete takes the whole item)?
pub fn asks_fields(privilege: &str) -> bool {
    privilege != "delete"
}

/// Does the question "what may they save" apply (only an add and an edit write)?
pub fn asks_save(privilege: &str) -> bool {
    matches!(privilege, "insert" | "update")
}

/// Which of the three answers a scope is: `all`, `own` or `rule` (a filter of its own is a rule, too).
pub fn scope_kind(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "all",
        Scope::Own(_) => "own",
        Scope::Rule(_) | Scope::Custom(_) => "rule",
    }
}

/// The scope after the person picked another answer: what they had made for it is kept, else a start is offered (the owner field, or
/// one empty row of the builder). With no owner to offer, "own" waits for the person to pick one.
pub fn with_kind(scope: &Scope, kind: &str, (owner, fields): (&str, &[String])) -> Scope {
    match (kind, scope) {
        ("own", Scope::Own(field)) if !field.is_empty() => scope.clone(),
        ("rule", Scope::Rule(_)) => scope.clone(),
        // A rule the person wrote as text stays so.
        ("rule", Scope::Custom(text)) if !text.trim().is_empty() => scope.clone(),
        ("own", _) => Scope::Own(owner.to_string()),
        ("rule", _) => Scope::Rule(vec![Cond::start(fields)]),
        _ => Scope::All,
    }
}

#[cfg(test)]
#[path = "scope_tests.rs"]
mod tests;
