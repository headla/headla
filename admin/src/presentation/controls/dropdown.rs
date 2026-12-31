//! The `dropdown` control (admin half): one choice from a dropdown; an optional field can be cleared. A choice that has a
//! colour in the options shows it as a dot before its words; the words are always there.

use crate::i18n::t;
use crate::components::Select;
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{choice_opts, labeled_for, Ctl};
use crate::app::state::FieldInfo;
use dioxus::prelude::*;

/// One choice from a dropdown; an optional field can be cleared.
#[component]
pub fn DropdownControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
) -> Element {
    rsx! {
        Select {
            id: "{testid}-input", value, options: choice_opts(&f), onchange, testid: "{testid}", aria_label: "{f.field}",
            clearable: !f.required, disabled, placeholder: if f.required { t!("common-choose") } else { t!("common-none-option") },
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `dropdown` control.
    Dropdown: "dropdown"
}

impl ControlView for Dropdown {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, .. } = c.clone();
        let inner = rsx! { DropdownControl { f, value, onchange, testid, disabled } };
        labeled_for(c, inner, VNode::empty())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("dropdown", "string", serde_json::json!("live")).choices(&["draft", "live"]).options(serde_json::json!({"colors": {"live": "green"}}))
    }
}
