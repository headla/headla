//! The `required` rule action: makes the field required while the condition holds.

use super::{RuleAction, Truth};
use crate::items::rules::{Form, Rule};
use crate::model::Field;
use serde_json::Value;

crate::registry_entry! {
    /// The `required` action.
    Required: "required", order 20
}

impl RuleAction for Required {
    fn label(&self) -> &'static str {
        "Required"
    }

    fn about(&self) -> &'static str {
        "Makes the field required while the condition holds."
    }

    fn reads_own_value(&self) -> bool {
        true
    }

    fn apply(&self, field: &Field, _rule: &Rule, truth: Truth, _value: Option<Value>, form: &mut Form) {
        if truth == Truth::Yes {
            form.required.insert(field.field.clone());
        }
    }
}
