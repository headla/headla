//! The `number` control (admin half): a number typed, with steppers and limits.

use crate::app::state::FieldInfo;
use crate::components::{Grid, NumberInput, NumberRule};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{labeled, Ctl};
use crate::util::options::read;
use dioxus::prelude::*;
use headla_core::items::decimal::Decimal;
use serde_json::Value;

/// The options of the `number` control: the limits and the step are decimals as they were set.
#[derive(Default)]
struct Options {
    step: Value,
    min: Value,
    max: Value,
    placeholder: String,
}

headla_wire::json_read!(Options {
    step: default,
    min: default,
    max: default,
    placeholder: default
});

impl Options {
    /// The numbers the field takes: between the limits, and whole ones in a field of whole numbers.
    fn rule(&self, kind: &str) -> NumberRule {
        let grid = if kind == "integer" { Grid::Whole } else { Grid::Any };
        NumberRule { min: exact(&self.min), max: exact(&self.max), grid }
    }
}

/// A limit or a step as exact decimal text, a whole one with no places: the API keeps 100 as 100.0, and nobody writes that. None when it
/// is not a number.
fn exact(v: &Value) -> Option<String> {
    let set = Decimal::of_value(v)?;
    let whole = set.with_scale(0);
    Some(if whole == set { whole.text() } else { set.text() })
}

/// A number typed, with steppers and limits.
#[component]
pub fn NumberControl(
    options: Value,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    label: String,
    kind: String,
) -> Element {
    let o: Options = read(&options);
    // The limits and the step are decimals written as they were set; the step is one unless the field says otherwise (the same for
    // whole numbers and decimals, so 19.99 goes to 20.99).
    let step = exact(&o.step).unwrap_or_else(|| "1".to_string());
    let NumberRule { min, max, grid } = o.rule(&kind);
    rsx! {
        NumberInput {
            value, aria_label: "{label}", testid: "{testid}", step, min, max, grid,
            placeholder: o.placeholder, readonly: disabled,
            onchange: move |v: String| onchange.call(v),
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `number` control.
    Number: "number"
}

impl ControlView for Number {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { NumberControl { options: f.control_options, value, onchange, testid, disabled, label, kind: f.kind } })
    }

    /// A number outside the limits, a fraction in a field of whole numbers, or text that is not a number (the box keeps them), is not saved.
    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        read::<Options>(&f.control_options).rule(&f.kind).problem(text, &f.title())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("number", "float", serde_json::json!(12.5)).options(serde_json::json!({"min": 0}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_number_outside_the_limits_of_the_field_is_a_problem_said_with_the_limits_as_people_write_them() {
        let f = FieldInfo { field: "price".into(), kind: "float".into(), control_options: json!({"min": 0.0, "max": 99.5}), ..FieldInfo::default() };
        for fine in ["", "0", "12.25", "99.5"] {
            assert_eq!(ENTRY.problem(&f, fine), None, "{fine}");
        }
        for wrong in ["1500", "99.6", "-1", "4-2"] {
            let said = ENTRY.problem(&f, wrong).unwrap_or_default();
            assert!(said.contains("from 0 to 99.5"), "{wrong}: {said}");
        }
        let open = FieldInfo { control_options: json!({"min": null, "max": null}), ..f };
        assert_eq!(ENTRY.problem(&open, "1500"), None);
        assert!(ENTRY.problem(&open, "abc").is_some());
        assert_eq!(ENTRY.problem(&open, "12.5"), None);
        let whole = FieldInfo { kind: "integer".into(), ..open };
        assert_eq!(ENTRY.problem(&whole, "12"), None);
        let said = ENTRY.problem(&whole, "12.5").unwrap_or_default();
        assert!(said.contains("whole number") && !said.contains("12.5"), "{said}");
    }

    #[test]
    fn a_whole_limit_is_written_with_no_places() {
        assert_eq!(exact(&json!(100.0)).as_deref(), Some("100"));
        assert_eq!(exact(&json!(0.5)).as_deref(), Some("0.5"));
        assert_eq!(exact(&json!(null)), None);
    }
}
