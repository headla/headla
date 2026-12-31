//! The `show` rule action: shows the field only while the condition holds.

use super::{RuleAction, Truth};
use crate::items::rules::{Form, Rule};
use crate::model::Field;
use serde_json::Value;

crate::registry_entry! {
    /// The `show` action.
    Show: "show", order 10
}

impl RuleAction for Show {
    fn label(&self) -> &'static str {
        "Show"
    }

    fn about(&self) -> &'static str {
        "Shows the field only while the condition holds."
    }

    fn apply(&self, field: &Field, _rule: &Rule, truth: Truth, _value: Option<Value>, form: &mut Form) {
        if truth != Truth::Yes {
            form.hidden.insert(field.field.clone());
        }
    }
}
