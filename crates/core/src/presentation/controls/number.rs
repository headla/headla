//! The `number` control: a number typed, with steppers.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// A number typed, with steppers.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct NumberOptions {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub placeholder: String,
}

impl Check for NumberOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        short("placeholder", &self.placeholder, MAX_PLACEHOLDER_LEN)?;
        if [self.min, self.max, self.step]
            .iter()
            .flatten()
            .any(|n| !n.is_finite())
        {
            return Err("min, max and step are numbers.".into());
        }
        if matches!((self.min, self.max), (Some(lo), Some(hi)) if lo > hi) {
            return Err("min is more than max.".into());
        }
        if self.step.is_some_and(|s| s <= 0.0) {
            return Err("step is more than 0.".into());
        }
        Ok(())
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[LOWEST, HIGHEST, STEPS_OF, option("placeholder", "Placeholder", OptionKind::Text)];

crate::presentation::entry::control_entry! {
    /// The `number` control.
    Number: "number", order 110,
    meta: ("Number", "A number typed in, with steppers.", "hash"),
    types: &[T::Integer, T::Float],
    rank: |field_type, _| matches!(field_type, T::Integer | T::Float).then_some(1),
    normalize: |options, field| normal::<NumberOptions>(options, field),
    check: number_value,
}

impl ControlScript for Number {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::Integer),
            BOX,
            Typed(&[Type("42")], "42", "42"),
            Typed(&[Type("7")], "7", "7"),
        )
        .options("{\"min\": 0, \"max\": 100}")
        .invalid(&["4-2", "250", "12.5"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_limit_is_optional_and_checked() {
        let field = FieldCtx { field_type: T::Float, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"min": null, "max": null, "step": null, "placeholder": ""}))
        );
        assert!(ENTRY.normalize(&json!({"min": 2, "max": 1}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"step": 0}), &field).is_err());
        let opts = ENTRY.normalize(&json!({"max": 5}), &field).unwrap_or_default();
        assert!(ENTRY.check_value(json!(6), &opts, &field, &CleanEnv::default()).is_err());
    }
}
