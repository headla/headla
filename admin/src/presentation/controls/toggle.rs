//! The `toggle` control (admin half): yes or no, with the words of the field.

use crate::components::Switch;
use crate::i18n::t;
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{labeled_with, Ctl, Heading};
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `toggle` control: the words next to the switch.
#[derive(Default)]
struct Options {
    label_on: String,
    label_off: String,
}

headla_wire::json_read!(Options {
    label_on: default,
    label_off: default
});

/// Yes or no, with the words of the field.
#[component]
pub fn ToggleControl(
    options: Value,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    /// What the field is called: the words of a state that the project did not word itself are made from it.
    #[props(default)]
    label: String,
) -> Element {
    let on = value == "true";
    let words = state_words(&read(&options), on, &label);
    rsx! { Switch { label: words, checked: on, testid: "{testid}", disabled, onchange: move |b: bool| onchange.call(b.to_string()) } }
}

/// The words next to the switch: the project's own, else "Yes" or "No" (issue #341: the field's name is the label right above the switch,
/// so the switch does not say it again).
fn state_words(o: &Options, on: bool, _label: &str) -> String {
    let own = if on { o.label_on.clone() } else { o.label_off.clone() };
    if !own.is_empty() {
        return own;
    }
    if on {
        t!("common-yes")
    } else {
        t!("common-no")
    }
}

headla_core::registry_entry! {
    /// The view of the `toggle` control.
    Toggle: "toggle"
}

impl ControlView for Toggle {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, .. } = c.clone();
        let inner = rsx! { ToggleControl { options: f.control_options, value, onchange, testid, disabled, label: c.label.clone() } };
        // The switch carries its own words: the label above it never has the star.
        let h = Heading {
            label: c.label.clone(),
            required: false,
            description: c.help.clone(),
            testid: c.testid.clone(),
            target: String::new(),
            lead: VNode::empty(),
        };
        labeled_with(h, inner)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("toggle", "boolean", serde_json::json!(true)).options(serde_json::json!({"label_on": "Yes", "label_off": "No"}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The closest test is `registry_tests::a_control_gives_the_sample_of_the_preview_when_the_type_has_none_of_its_own`; it is about samples,
    // and this is about the words next to a switch (issue #316), which are made in this file.
    #[test]
    fn a_switch_says_yes_or_no_and_never_repeats_its_label() {
        let none = json!({});
        assert_eq!(state_words(&read(&none), true, "Featured"), "Yes");
        assert_eq!(state_words(&read(&none), false, "Featured"), "No");
        // Words the project wrote itself are kept.
        let own = json!({"label_on": "Shown", "label_off": "Hidden"});
        assert_eq!(state_words(&read(&own), false, "Featured"), "Hidden");
        assert_eq!(state_words(&read(&own), true, "Featured"), "Shown");
    }
}
