//! Gallery: the on and off controls (Switch, Checkbox, CheckboxGroup, RadioGroup, SegmentedControl).

use super::{Demo, Section};
use crate::components::{Checkbox, CheckboxGroup, Opt, RadioGroup, SegmentedControl, Switch};
use dioxus::prelude::*;

fn sizes() -> Vec<Opt> {
    vec![
        Opt::new("s", "Small"),
        Opt::new("m", "Medium"),
        Opt::new("l", "Large"),
        Opt::new("x", "Extra large").disabled(),
    ]
}

#[component]
fn SwitchDemos() -> Element {
    let (mut on, mut a, mut b) = (
        use_signal(|| true),
        use_signal(|| true),
        use_signal(|| false),
    );
    rsx! {
        Demo { title: "Switch",
            Switch { label: "Send me email", checked: on(), testid: "g-switch", onchange: move |v: bool| on.set(v) }
        }
        Demo { title: "Switch, disabled",
            Switch { label: "Locked on", checked: true, disabled: true, testid: "g-switch-disabled", onchange: |_| {} }
        }
        Demo { title: "Switch, read-only",
            Switch { label: "Fixed", checked: true, readonly: true, testid: "g-switch-readonly", onchange: |_| {} }
        }
        Demo { title: "Checkbox",
            Checkbox { label: "I agree", checked: a(), testid: "g-checkbox", onchange: move |v: bool| a.set(v) }
        }
        Demo { title: "Checkbox, partly chosen",
            Checkbox { label: "All columns", checked: false, mixed: true, testid: "g-checkbox-mixed", onchange: move |v: bool| b.set(v) }
        }
        Demo { title: "Checkbox, disabled",
            Checkbox { label: "Not available", checked: false, disabled: true, testid: "g-checkbox-disabled", onchange: |_| {} }
        }
        Demo { title: "Checkbox, invalid",
            div { class: "field",
                Checkbox { label: "Accept the terms", checked: b(), invalid: true, testid: "g-checkbox-invalid", onchange: move |v: bool| b.set(v) }
                div { class: "error-text", "You must accept." }
            }
        }
    }
}

#[component]
fn GroupDemos() -> Element {
    let (mut picked, mut radio, mut seg) = (
        use_signal(|| vec!["m".to_string()]),
        use_signal(|| "m".to_string()),
        use_signal(|| "m".to_string()),
    );
    rsx! {
        Demo { title: "Checkbox group",
            CheckboxGroup { label: "Sizes", options: sizes(), value: picked(), testid: "g-checkgroup", onchange: move |v: Vec<String>| picked.set(v) }
        }
        Demo { title: "Radio group: arrow keys choose",
            RadioGroup { label: "Size", options: sizes(), value: radio(), testid: "g-radio", onchange: move |v: String| radio.set(v) }
        }
        Demo { title: "Segmented control",
            SegmentedControl { label: "Size", options: sizes(), value: seg(), testid: "g-segmented", onchange: move |v: String| seg.set(v) }
        }
        Demo { title: "Radio group, disabled",
            RadioGroup { label: "Disabled size", options: sizes(), value: "s", disabled: true, testid: "g-radio-disabled", onchange: |_| {} }
        }
    }
}

#[component]
pub fn SwitchSections() -> Element {
    rsx! {
        Section { id: "switches", title: "Switch and Checkbox", note: "On and off. A switch takes effect at once; a checkbox is part of a form.", SwitchDemos {} }
        Section { id: "groups", title: "CheckboxGroup, RadioGroup and SegmentedControl", note: "Several of many, one of many, and one of a few as a bar.", GroupDemos {} }
    }
}
