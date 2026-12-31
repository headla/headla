//! The `slider` control: a number on a scale.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, Typed};

/// A slider.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SliderOptions {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Default for SliderOptions {
    fn default() -> Self {
        SliderOptions {
            min: 0.0,
            max: 100.0,
            step: 1.0,
        }
    }
}

impl Check for SliderOptions {
    fn check(&self, field: &FieldCtx) -> Result<(), String> {
        if !(self.min.is_finite() && self.max.is_finite() && self.step.is_finite()) {
            return Err("min, max and step are numbers.".into());
        }
        if self.min >= self.max {
            return Err("min is less than max.".into());
        }
        if self.step <= 0.0 || self.step > self.max - self.min {
            return Err("step is more than 0 and at most the span from min to max.".into());
        }
        if field.field_type == T::Integer && (self.min.fract() != 0.0 || self.step.fract() != 0.0) {
            return Err("min and step are whole numbers for a whole-number field.".into());
        }
        Ok(())
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[LOWEST, HIGHEST, STEPS_OF];

crate::presentation::entry::control_entry! {
    /// The `slider` control.
    Slider: "slider", order 100,
    meta: ("Slider", "A number on a scale between a lowest and a highest value.", "sliders-horizontal"),
    types: &[T::Integer, T::Float],
    rank: |_, _| None,
    normalize: |options, field| normal::<SliderOptions>(options, field),
    check: number_value,
}

impl ControlScript for Slider {
    fn script(&self) -> Script {
        Script {
            first: Sample { acts: &[Type("40")], shown: "40", stored: "40" },
            keys: Sample { acts: &[Key("End")], shown: "100", stored: "100" },
            clear: &[Click("[data-testid={id}-clear]")],
            ..Script::typed(Setup::Field(T::Integer), "[data-testid={id}-number]", Typed(&[Type("40")], "40", "40"), Typed(&[Type("70")], "70", "70"))
        }
        // Steps of five, so that a number between two steps (42, or 7.4) is not a value of the scale.
        .options("{\"step\": 5}")
        .invalid(&["250", "4-2", "42", "7.4"])
        .range()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_checked_and_a_value_stays_on_it() {
        let field = FieldCtx { field_type: T::Integer, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"min": 0.0, "max": 100.0, "step": 1.0}))
        );
        assert!(ENTRY.normalize(&json!({"min": 5, "max": 5}), &field).unwrap_err().contains("min is less than max"));
        assert!(ENTRY.normalize(&json!({"step": 0}), &field).unwrap_err().contains("step"));
        assert!(ENTRY.normalize(&json!({"step": 0.5}), &field).unwrap_err().contains("whole"));
        let opts = ENTRY.normalize(&json!({"min": 10, "max": 20}), &field).unwrap_or_default();
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!(15), &opts, &field, &env).is_ok());
        assert!(ENTRY.check_value(json!(9), &opts, &field, &env).unwrap_err().contains("at least"));
        assert!(ENTRY.check_value(json!(21), &opts, &field, &env).unwrap_err().contains("at most"));
    }
}
