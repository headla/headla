//! The `valid` rule action: refuses the item when the condition does not hold, with a message.

use super::{RuleAction, Truth};
use crate::items::rules::{Form, Rule};
use crate::items::told;
use crate::model::Field;
use serde_json::Value;

crate::registry_entry! {
    /// The `valid` action.
    Valid: "valid", order 50
}

impl RuleAction for Valid {
    fn label(&self) -> &'static str {
        "Valid when"
    }

    fn about(&self) -> &'static str {
        "Refuses the item when the condition does not hold, with a message."
    }

    fn needs_message(&self) -> bool {
        true
    }

    fn apply(&self, field: &Field, rule: &Rule, truth: Truth, _value: Option<Value>, form: &mut Form) {
        if truth == Truth::No {
            let message = rule.message.clone().filter(|m| !m.trim().is_empty());
            let said = message.unwrap_or_else(|| format!("{} is not valid.", told(&field.title())));
            form.invalid.push((field.field.clone(), said));
        }
    }
}
