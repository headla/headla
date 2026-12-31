//! Gallery: the date and time inputs.

use super::{Demo, Section};
use crate::components::{DateInput, DateRangeInput, DateTimeInput, TimeInput};
use dioxus::prelude::*;

#[component]
fn DateDemos() -> Element {
    let (mut day, mut limited) = (
        use_signal(|| "2026-11-26".to_string()),
        use_signal(String::new),
    );
    rsx! {
        Demo { title: "Typed in your locale or as 2026-11-26, or picked",
            DateInput { value: day(), testid: "g-date", aria_label: "Date", onchange: move |v: String| day.set(v) }
        }
        Demo { title: "Only between 2026-11-10 and 2026-12-20",
            DateInput { value: limited(), testid: "g-date-limited", aria_label: "Date in range", min: "2026-11-10", max: "2026-12-20", onchange: move |v: String| limited.set(v) }
        }
        Demo { title: "Disabled",
            DateInput { value: "2026-11-26", testid: "g-date-disabled", aria_label: "Disabled date", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Read-only",
            DateInput { value: "2026-11-26", testid: "g-date-readonly", aria_label: "Read-only date", readonly: true, onchange: |_| {} }
        }
        Demo { title: "Invalid",
            div { class: "field",
                DateInput { value: "", testid: "g-date-invalid", aria_label: "Required date", invalid: true, onchange: |_| {} }
                div { class: "error-text", "Enter a date." }
            }
        }
    }
}

#[component]
fn TimeDemos() -> Element {
    let (mut at, mut stamp) = (
        use_signal(|| "09:30".to_string()),
        use_signal(|| "2026-11-26T09:30".to_string()),
    );
    rsx! {
        Demo { title: "Time: 09:30, Arrow keys change it",
            TimeInput { value: at(), testid: "g-time", aria_label: "Time", onchange: move |v: String| at.set(v) }
        }
        Demo { title: "Date and time, with its zone",
            DateTimeInput { value: stamp(), testid: "g-datetime", aria_label: "Date and time", onchange: move |v: String| stamp.set(v) }
        }
        Demo { title: "Disabled",
            TimeInput { value: "09:30", testid: "g-time-disabled", aria_label: "Disabled time", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Invalid",
            TimeInput { value: "", testid: "g-time-invalid", aria_label: "Required time", invalid: true, onchange: |_| {} }
        }
    }
}

#[component]
fn RangeDemos() -> Element {
    let (mut range, mut plain) = (
        use_signal(|| ("2026-11-01".to_string(), "2026-11-26".to_string())),
        use_signal(|| (String::new(), String::new())),
    );
    rsx! {
        Demo { title: "Range with quick ranges",
            DateRangeInput { from: range().0, to: range().1, testid: "g-range", aria_label: "Dates", onchange: move |r: (String, String)| range.set(r) }
        }
        Demo { title: "Range without quick ranges",
            DateRangeInput { from: plain().0, to: plain().1, testid: "g-range-plain", aria_label: "Plain dates", quick: false, onchange: move |r: (String, String)| plain.set(r) }
        }
        Demo { title: "Disabled",
            DateRangeInput { from: "2026-11-01", to: "2026-11-26", testid: "g-range-disabled", aria_label: "Disabled dates", disabled: true, onchange: |_| {} }
        }
        Demo { title: "Invalid: the first day is after the last",
            DateRangeInput { from: "2026-11-26", to: "2026-11-01", testid: "g-range-invalid", aria_label: "Wrong dates", onchange: |_| {} }
        }
    }
}

#[component]
pub fn DateSections() -> Element {
    rsx! {
        Section { id: "dates", title: "DateInput", note: "Typed entry in the locale's order plus a calendar; ISO 8601 in and out.", DateDemos {} }
        Section { id: "times", title: "TimeInput and DateTimeInput", note: "A time as hh:mm, and a date with a time and the zone it is read in.", TimeDemos {} }
        Section { id: "ranges", title: "DateRangeInput", note: "Two typed days and a calendar where two clicks choose the range; quick ranges for filters.", RangeDemos {} }
    }
}
