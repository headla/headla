//! The `list-picker` control (admin half): the items of another collection that point at this one (a one-to-many), as a
//! list of checkboxes that scrolls; the items it lists are the ones the page loaded, up to the `limit` of the options.

use crate::components::CheckboxGroup;
use crate::i18n::t;
use crate::presentation::prelude::*;
use crate::presentation::shared::many::listed;

/// The items of the related collection as a scrolling list of checkboxes; the form keeps the chosen keys as a list.
#[component]
pub fn ListPickerControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    options: Offered,
) -> Element {
    let loading = !matches!(options, Offered::Known(_));
    let opts = listed(&f, &options);
    rsx! {
        div { class: "rel-list", "aria-busy": if loading { "true" } else { "false" },
            // The choices are still on their way: the list says so, and keeps its place (it has its height in the style sheet), so the fields
            // under it do not move when they come (issue #1394).
            if loading {
                div { class: "dimmed", "data-testid": "{testid}-loading", {t!("common-loading")} }
            } else if opts.is_empty() {
                div { class: "dimmed", "data-testid": "{testid}-empty", {t!("controls-list-picker-nothing-to-pick-from-yet")} }
            }
            CheckboxGroup {
                label: "{f.field}", options: opts, value: list_of(&value), testid: "{testid}", readonly: disabled,
                onchange: move |l: Vec<String>| onchange.call(list_text(&l)),
            }
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `list-picker` control.
    ListPicker: "list-picker"
}

impl ControlView for ListPicker {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, options, disabled, testid, .. } = c.clone();
        labeled(c, rsx! { ListPickerControl { f, value, onchange, testid, disabled, options } })
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("list-picker", "o2m", serde_json::json!(["2"])).items(&[
            ("1", &t!("controls-list-picker-first-comment-1")),
            ("2", &t!("controls-list-picker-second-comment-2")),
            ("3", &t!("controls-list-picker-third-comment-3")),
        ])
    }
}
