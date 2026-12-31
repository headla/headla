//! The `checkboxes` control (admin half): several choices as checkboxes, all shown.

use crate::components::CheckboxGroup;
use crate::presentation::prelude::*;
use crate::presentation::shared::max_choices;

/// Several choices as checkboxes, all shown.
#[component]
pub fn CheckboxesControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    label: String,
) -> Element {
    let horizontal = in_a_row(&f);
    let max = max_choices(&f);
    rsx! {
        div { class: if horizontal { "choice-row" } else { "choice-col" },
            CheckboxGroup {
                label, options: choice_opts(&f), value: list_of(&value), testid: "{testid}", readonly: disabled,
                onchange: move |l: Vec<String>| onchange.call(kept(l, max)),
            }
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `checkboxes` control.
    Checkboxes: "checkboxes"
}

impl ControlView for Checkboxes {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { CheckboxesControl { f, value, onchange, testid, disabled, label } })
    }

    fn sample(&self, f: &FieldInfo) -> Option<Value> {
        sample_list(f)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("checkboxes", "json", serde_json::json!(["web"])).choices(&["web", "mail", "print"])
    }
}
