//! The legend of the red star: one line at the top of a form that has required fields, so the star means something to a
//! reader who has not met it before (issue #342). The star itself is hidden from screen readers, which hear "required"
//! from each field.

use crate::i18n::t;
use dioxus::prelude::*;

/// "* marks a required field", with the star drawn as the fields draw it.
#[component]
pub fn RequiredNote() -> Element {
    rsx! {
        p { class: "description required-note", "data-testid": "required-note",
            span { class: "req", "aria-hidden": "true", "*" }
            " "
            {t!("common-marks-a-required-field")}
        }
    }
}
