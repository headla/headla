//! NumberInput (WAI-ARIA Authoring Practices "Spinbutton"): a text field with `role="spinbutton"`
//! that takes a typed number in the locale's form (`12,5` or `12.5`) and has minus and plus
//! buttons. Arrow Up and Down add `step` to the value, Page Up and Page Down ten steps, Home and End go
//! to `min` and `max`. The value is exact decimal text (`19.99`, `1234.50`; issue #253), never a float, so what is
//! typed is what is kept and a step adds exactly. Text that is not a number, or a number the box does not take (`rule.rs`), stays in the
//! field when the person leaves it, marks the field invalid, says what is expected under it, and keeps the form from saving (issue #270).

mod parse;
mod rule;

use crate::components::inputs::frame::field_props;
use crate::components::{icons, TypedInput};
use crate::i18n::t;
use crate::util::unique_id;
use dioxus::prelude::*;
pub use parse::{as_float, box_style, browser_decimal, format_number};
pub use rule::{Grid, NumberRule};

/// `aria-valuenow`: the value when it is a number (the box may hold other text, which is no number to say).
fn value_now(value: &str) -> Option<String> {
    as_float(value).map(|_| value.to_string())
}

/// What the box says to a screen reader: `aria-valuenow`, `aria-valuemin`, `aria-valuemax`. The limits are the rule's (whole numbers
/// for a whole grid), the same the keys move to.
fn aria_range(rule: &NumberRule, value: &str) -> (Option<String>, Option<String>, Option<String>) {
    let (min, max) = rule.limits();
    (value_now(value), min, max)
}

field_props! {
    /// What a NumberInput is given.
    pub struct NumberProps {
        /// The number as exact decimal text (`19.99`), or empty.
        pub value: String,
        /// Called with the number as exact decimal text (an empty text: nothing).
        pub onchange: EventHandler<String>,
        #[props(default)]
        pub min: Option<String>,
        #[props(default)]
        pub max: Option<String>,
        #[props(default = "1".to_string())]
        pub step: String,
        /// Which numbers between the limits are values (all of them, unless it is given).
        #[props(default)]
        pub grid: Grid,
        #[props(default)]
        pub placeholder: String,
        #[props(default = true)]
        pub steppers: bool,
        /// Pass wrong text on too, so that a form does not save (the default): a number it does not take as exact decimal text, other
        /// text as it was typed. When false the value stays as it is.
        #[props(default = true)]
        pub keep_wrong: bool,
    }
}

/// The decrease and the increase button, beside each other at the right edge of the box, each as high as the box and behind a line; the
/// same at every width, only wider on a phone (issue #270).
#[component]
fn Steppers(testid: String, disabled: bool, on_step: EventHandler<i32>) -> Element {
    rsx! {
        div { class: "stepper",
            button { class: "field-btn step-btn icon-tip", r#type: "button", tabindex: "-1", disabled, "aria-label": t!("components-number-input-decrease"),
                "data-testid": "{testid}-down", onclick: move |_| on_step.call(-1), {icons::icon("chevron-down", 16)} }
            button { class: "field-btn step-btn icon-tip", r#type: "button", tabindex: "-1", disabled, "aria-label": t!("components-number-input-increase"),
                "data-testid": "{testid}-up", onclick: move |_| on_step.call(1), {icons::icon("chevron-up", 16)} }
        }
    }
}

#[component]
pub fn NumberInput(props: NumberProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("number")
        } else {
            given
        }
    });
    let decimal = browser_decimal();
    let (value, onchange) = (props.value.clone(), props.onchange);
    let rule = NumberRule {
        min: props.min.clone(),
        max: props.max.clone(),
        grid: props.grid.clone(),
    };
    // The limits the keys use, which `aria-valuemin` and `aria-valuemax` say too.
    let range = aria_range(&rule, &value);
    let (min, max) = (range.1.clone(), range.2.clone());
    let expected = rule.expected();
    let (typed_rule, key_rule, step_rule) = (rule.clone(), rule.clone(), rule);
    let check = Callback::new(move |text: String| typed_rule.read(&text, decimal));
    // The value comes back in canonical form (`12.5`) in every locale.
    let on_text = move |text: String| onchange.call(text);
    let (key_value_now, key_step) = (value.clone(), props.step.clone());
    let on_key = move |e: KeyboardEvent| {
        let key = e.key().to_string();
        if let Some(v) = key_rule
            .key_value(&key_value_now, &key, &key_step)
            .filter(|_| !props.readonly)
        {
            e.prevent_default();
            onchange.call(v);
        }
    };
    let (step_value, step_by) = (value.clone(), props.step.clone());
    let on_step = move |n: i32| onchange.call(step_rule.stepped(&step_value, n, &step_by));
    rsx! {
        TypedInput {
            // A number that cannot be typed in is written as the lists write it, with its thousands grouped ("1,840", issue #341).
            shown: if props.readonly { crate::i18n::numbers::decimal_text(&value, None, &crate::i18n::env()) } else { format_number(&value, decimal) }, check,
            onchange: move |t: String| on_text(t), value: value.clone(), id, class: "number-box",
            testid: props.testid.clone(), aria_label: props.aria_label.clone(), placeholder: props.placeholder.clone(),
            expected, keep_wrong: props.keep_wrong,
            inputmode: "decimal", role: "spinbutton", disabled: props.disabled, readonly: props.readonly, invalid: props.invalid,
            on_key, style: box_style(min.as_deref(), max.as_deref()),
            range,
            if props.steppers && !props.readonly { Steppers { testid: props.testid.clone(), disabled: props.disabled, on_step } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No test looked at `aria-valuenow`; those of `rule_tests.rs` are about the rule, not about what the box says to a screen reader.
    #[test]
    fn only_a_number_is_said_as_the_value_now() {
        assert_eq!(value_now("12.50").as_deref(), Some("12.50"));
        for text in ["", "4-2", "abc"] {
            assert_eq!(value_now(text), None, "{text}");
        }
    }

    // Closest test: the one above (same seam, what the box says to a screen reader); `rule_tests.rs` only checks `rule.limits()`, not
    // that the box passes those limits on as `aria-valuemin` and `aria-valuemax`.
    #[test]
    fn the_box_says_the_whole_number_limits_not_the_typed_ones() {
        let rule = NumberRule {
            min: Some("0.5".into()),
            max: Some("9.5".into()),
            grid: Grid::Whole,
        };
        assert_eq!(
            aria_range(&rule, "4"),
            (Some("4".into()), Some("1".into()), Some("9".into()))
        );
        let any = NumberRule {
            grid: Grid::Any,
            ..rule
        };
        assert_eq!(
            aria_range(&any, "abc"),
            (None, Some("0.5".into()), Some("9.5".into()))
        );
    }
}
