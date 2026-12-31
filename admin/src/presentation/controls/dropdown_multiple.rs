//! The `dropdown-multiple` control (admin half): several choices from a dropdown, shown as chips.

use crate::components::MultiSelect;
use crate::presentation::prelude::*;
use crate::presentation::shared::max_choices;

/// Several choices from a dropdown, shown as chips.
#[component]
pub fn MultiControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
) -> Element {
    let max = max_choices(&f);
    rsx! {
        MultiSelect {
            value: list_of(&value), options: choice_opts(&f), testid: "{testid}", aria_label: "{f.field}",
            readonly: disabled, onchange: move |l: Vec<String>| onchange.call(kept(l, max)),
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `dropdown-multiple` control.
    DropdownMultiple: "dropdown-multiple"
}

impl ControlView for DropdownMultiple {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, .. } = c.clone();
        labeled(c, rsx! { MultiControl { f, value, onchange, testid, disabled } })
    }

    fn sample(&self, f: &FieldInfo) -> Option<Value> {
        sample_list(f)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("dropdown-multiple", "json", serde_json::json!(["a", "b"])).choices(&["a", "b", "c"])
    }
}
