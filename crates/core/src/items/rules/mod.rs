//! Calculated fields and form rules (issue #95). A field may have a `formula`, and rules: a condition on the other fields and
//! what it does to this one (an entry of `actions/`: `show`, `required`, `readonly`, `set`, `valid`). `evaluate` is the one
//! pure function that the server enforces and the admin previews with, so the form and the API cannot disagree; `write` is what
//! the server does with a payload, and `check` is what a data model change must pass.

mod check;
mod evaluate;
mod order;
mod write;

pub mod actions;

pub use actions::{RuleAction, Truth};
pub use check::{check_change, check_collection, drop_idle_values, reader_of};
pub use evaluate::{evaluate, Form};
pub use write::{on_write, on_write_with_links};

use serde::{Deserialize, Serialize};

/// The most rules one field has.
pub const MAX_RULES: usize = 20;
/// The longest message of a rule, in characters.
pub const MAX_MESSAGE: usize = 200;

/// One rule of a field: when `when` holds, the action does its work on the field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// The id of the action (`required`, `readonly`, `show`, `set`, `valid`).
    pub action: String,
    /// The condition, an expression over the other fields (`type == "event"`).
    pub when: String,
    /// `set`: the expression that gives the new value (`0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// `valid`: what to tell the person when the condition does not hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// The formula a request writes: text, or null and empty text for none.
pub fn formula_from(v: &serde_json::Value) -> crate::ApiResult<Option<String>> {
    match v {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::String(s) => Ok(Some(s.trim().to_string()).filter(|s| !s.is_empty())),
        _ => Err(crate::ApiError::field("formula", "The formula is text.")),
    }
}

/// The rules a request writes: a list of rules, or null for none.
pub fn rules_from(v: &serde_json::Value) -> crate::ApiResult<Vec<Rule>> {
    if v.is_null() {
        return Ok(vec![]);
    }
    serde_json::from_value(v.clone()).map_err(|_| {
        crate::ApiError::field(
            "rules",
            "The rules are a list of objects with an action and a when.",
        )
    })
}

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod compared_tests;
#[cfg(test)]
mod json_field_tests;
#[cfg(test)]
mod offered_tests;
#[cfg(test)]
mod older_formula_tests;
#[cfg(test)]
mod older_link_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod write_log_tests;
#[cfg(test)]
mod write_tests;
