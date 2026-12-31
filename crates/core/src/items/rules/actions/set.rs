//! The `set` rule action: gives the field the value of an expression while the condition holds.

use super::{Phase, RuleAction, Truth};
use crate::items::rules::evaluate::fitted;
use crate::items::rules::{Form, Rule};
use crate::model::Field;
use serde_json::Value;

crate::registry_entry! {
    /// The `set` action.
    SetValue: "set", order 40
}

impl RuleAction for SetValue {
    fn label(&self) -> &'static str {
        "Set a value"
    }

    fn about(&self) -> &'static str {
        "Gives the field the value of an expression while the condition holds."
    }

    fn needs_value(&self) -> bool {
        true
    }

    fn phase(&self) -> Phase {
        Phase::Before
    }

    fn apply(&self, field: &Field, _rule: &Rule, truth: Truth, value: Option<Value>, form: &mut Form) {
        if let (Truth::Yes, Some(v)) = (truth, value) {
            form.set.insert(field.field.clone());
            form.values.insert(field.field.clone(), fitted(field, v));
        }
    }
}
