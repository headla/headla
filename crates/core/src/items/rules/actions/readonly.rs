//! The `readonly` rule action: locks the field while the condition holds. On a field without a column the lock is on which items are
//! linked: a write through the field that links or unlinks one is refused, and the same links pass.

use super::{RuleAction, Truth};
use crate::items::rules::{Form, Rule};
use crate::model::Field;
use serde_json::Value;

crate::registry_entry! {
    /// The `readonly` action.
    Readonly: "readonly", order 30
}

impl RuleAction for Readonly {
    fn label(&self) -> &'static str {
        "Read-only"
    }

    fn about(&self) -> &'static str {
        "Locks the field while the condition holds."
    }

    fn apply(&self, field: &Field, _rule: &Rule, truth: Truth, _value: Option<Value>, form: &mut Form) {
        if truth == Truth::Yes {
            form.readonly.insert(field.field.clone());
        }
    }
}
