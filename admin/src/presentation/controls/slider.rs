//! The `slider` control (admin half): a number on a scale, with a number box for an exact value; an optional field can be
//! cleared with the compact button beside it (an unset slider shows a hollow knob at its minimum, an empty box with its lowest and highest values as the hint, and the clear
//! button greyed out).

use crate::app::state::FieldInfo;
use crate::i18n::t;
use crate::components::{as_float, nine, slider_rule, Slider};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{labeled, Ctl};
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `slider` control: the scale (0 to 100 in steps of 1 when not set).
#[derive(Default)]
struct Scale {
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
}

headla_wire::json_read!(Scale { min, max, step });

impl Scale {
    /// The scale of a whole-number field: it starts at the first whole number inside its start, ends on the last one inside its end, and
    /// steps by whole numbers, so nothing is rounded after the check.
    fn whole(mut self) -> Self {
        self.min = self.min.map(f64::ceil);
        self.max = self.max.map(f64::floor);
        self.step = self.step.map(|s| s.round().max(1.0));
        self
    }

    /// The scale of a field of this kind.
    fn of(options: &Value, kind: &str) -> Self {
        let scale: Scale = read(options);
        if kind == "integer" { scale.whole() } else { scale }
    }

    fn min(&self) -> f64 {
        self.min.unwrap_or(0.0)
    }

    fn max(&self) -> f64 {
        self.max.unwrap_or(100.0)
    }

    fn step(&self) -> f64 {
        self.step.unwrap_or(1.0)
    }

    /// What is wrong with the text of the form: it is not a value of the scale.
    fn problem(&self, text: &str, label: &str) -> Option<String> {
        slider_rule(self.min(), self.max(), self.step()).problem(text, label)
    }

    /// Where the thumb stands for the text of the form; None (a hollow thumb) when that is no place on the scale. A thumb at the end for
    /// a number past the end would read as the highest value.
    fn place(&self, text: &str) -> Option<f64> {
        as_float(text).filter(|v| (nine(self.min())..=self.max()).contains(v))
    }
}

/// A number on a scale; an optional field can be cleared (an unset slider shows a hollow knob at its minimum).
#[component]
pub fn SliderControl(
    options: Value,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    label: String,
    required: bool,
    integer: bool,
) -> Element {
    let o = Scale::of(&options, if integer { "integer" } else { "float" });
    let (min, max, step) = (o.min(), o.max(), o.step());
    // Text of the number box that is not a value of the scale stays in the form as it is, so the box keeps it and nothing is saved.
    let wrong = if o.problem(&value, &label).is_some() { value.clone() } else { String::new() };
    let set = o.place(&value);
    let empty = value.trim().is_empty();
    let onclear = (!required && !disabled).then_some(EventHandler::new(move |()| onchange.call(String::new())));
    rsx! {
        Slider {
            value: set.unwrap_or(min), unset: set.is_none(), min, max, step, label, testid: "{testid}", disabled, onclear,
            wrong, onwrong: EventHandler::new(move |text: String| onchange.call(text)),
            onchange: move |v: f64| onchange.call(if integer { format!("{}", v.round() as i64) } else { v.to_string() }),
        }
        if empty {
            div { class: "description", {t!("controls-slider-not-set-move-slider-to")} }
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `slider` control.
    SliderView: "slider"
}

impl ControlView for SliderView {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        let integer = f.kind == "integer";
        let inner = rsx! { SliderControl { options: f.control_options, value, onchange, testid, disabled, label, required: f.required, integer } };
        labeled(c, inner)
    }

    /// A number outside the scale or between two steps, or text that is not a number (typed in the number box, which keeps it), is not saved.
    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        Scale::of(&f.control_options, &f.kind).problem(text, &f.title())
    }

    fn sample(&self, f: &FieldInfo) -> Option<Value> {
        let o = Scale::of(&f.control_options, &f.kind);
        let middle = (o.min() + o.max()) / 2.0;
        match f.kind.as_str() {
            "integer" => Some(serde_json::json!(middle.round() as i64)),
            "float" => Some(serde_json::json!(middle)),
            _ => None,
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("slider", "integer", serde_json::json!(40)).options(serde_json::json!({"min": 0, "max": 100, "step": 5}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_number_on_the_scale_is_saved() {
        let f = FieldInfo { field: "level".into(), kind: "integer".into(), control_options: json!({"min": -10.0, "max": 50.0}), ..FieldInfo::default() };
        for fine in ["", "-10", "0", "50"] {
            assert_eq!(ENTRY.problem(&f, fine), None, "{fine}");
        }
        for wrong in ["51", "-11", "-", "4-2", "1e1"] {
            let said = ENTRY.problem(&f, wrong).unwrap_or_default();
            assert!(said.contains("from -10 to 50"), "{wrong}: {said}");
        }
        let plain = FieldInfo { control_options: json!({}), ..f.clone() };
        assert!(ENTRY.problem(&plain, "101").unwrap_or_default().contains("from 0 to 100"));
        assert!(ENTRY.problem(&plain, "7.4").unwrap_or_default().contains("whole number"), "a step of one");
        let fives = FieldInfo { control_options: json!({"step": 5.0}), ..f };
        assert_eq!(ENTRY.problem(&fives, "45"), None);
        assert!(ENTRY.problem(&fives, "42").unwrap_or_default().contains("in steps of 5"));
    }

    // The closest test is `only_a_number_on_the_scale_is_saved` (a float field with a whole scale); this one is a whole-number field whose
    // scale ends between two whole numbers.
    #[test]
    fn a_whole_number_slider_ends_on_a_whole_number() {
        let f = FieldInfo { field: "level".into(), kind: "integer".into(), control_options: json!({"min": 0.5, "max": 9.5}), ..FieldInfo::default() };
        let said = ENTRY.problem(&f, "9.5").unwrap_or_default();
        assert!(said.contains("whole number from 1 to 9"), "{said}");
        for fine in ["1", "9"] {
            assert_eq!(ENTRY.problem(&f, fine), None, "{fine}");
        }
        assert!(ENTRY.problem(&f, "10").is_some() && ENTRY.problem(&f, "0.5").is_some());
    }

    // The closest test is `only_a_number_on_the_scale_is_saved`; it is about what is saved, and this one about what is drawn.
    #[test]
    fn the_thumb_stands_only_where_the_number_is() {
        let o = Scale { min: Some(-10.0), max: Some(50.0), step: Some(5.0) };
        assert_eq!((o.place("-10"), o.place("50"), o.place("42")), (Some(-10.0), Some(50.0), Some(42.0)));
        for nowhere in ["", "51", "-11", "4-2"] {
            assert_eq!(o.place(nowhere), None, "{nowhere}");
        }
    }
}
