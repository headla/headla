//! The `radio` control (admin half): one choice from radio buttons, all shown.

use crate::components::RadioGroup;
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{choice_opts, in_a_row, labeled, Ctl};
use crate::app::state::FieldInfo;
use crate::i18n::t;
use dioxus::prelude::*;

/// One choice from radio buttons, all shown.
#[component]
pub fn RadioControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    label: String,
) -> Element {
    // Short choices flow in columns; "vertical" stacks them.
    let horizontal = in_a_row(&f);
    // An optional choice can be cleared (a required one always has a value); the clear button is a text button, not an icon,
    // so its name says what it does.
    let clearable = !f.required && !disabled && !value.is_empty();
    let clear = t!("controls-radio-clear");
    // The clear button sits at the end of the choices, in the same row (or under them when the choices stack), at the height of the
    // other buttons of the form (Now and Clear of a date), centred on the radios' line.
    rsx! {
        div { class: "choice-field",
            div { class: if horizontal { "choice-row choice-radio" } else { "choice-col" },
                RadioGroup { label, options: choice_opts(&f), value, onchange, testid: "{testid}", disabled }
                if clearable {
                    button { class: "btn btn-default choice-clear", r#type: "button", "data-testid": "{testid}-clear", onclick: move |_| onchange.call(String::new()), "{clear}" }
                }
            }
        }
    }
}

/// The hint under the radio choice: the field's own help text, or, for an optional choice that can be changed and has none,
/// what clearing it does (issue #546 review), so the clear button at the end of the row is not a surprise.
fn help_of(help: &str, required: bool, disabled: bool) -> String {
    if help.is_empty() && !required && !disabled {
        t!("controls-radio-clear-hint")
    } else {
        help.to_string()
    }
}

headla_core::registry_entry! {
    /// The view of the `radio` control.
    Radio: "radio"
}

impl ControlView for Radio {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        let c = Ctl { help: help_of(&c.help, f.required, disabled), ..c.clone() };
        labeled(&c, rsx! { RadioControl { f, value, onchange, testid, disabled, label } })
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("radio", "string", serde_json::json!("draft")).choices(&["draft", "live"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is the step `control-radio-clear` (`crates/check`), which clicks the clear button; it cannot be extended to the
    // words, because a self-test reads the page in one language and does not see when a field's own help text is kept.
    #[test]
    fn an_optional_choice_says_what_clearing_does_unless_the_field_has_its_own_help() {
        let said = help_of("", false, false);
        assert!(!said.is_empty(), "an optional choice that can be cleared gets a hint");
        assert_eq!(help_of("How the article feels.", false, false), "How the article feels.", "the field's own help text is kept");
        assert!(help_of("", true, false).is_empty(), "a required choice is never cleared");
        assert!(help_of("", false, true).is_empty(), "nor one that cannot be changed");
    }
}
