//! The `date` control (admin half): a day (saved as midnight).

use crate::app::state::FieldInfo;
use crate::presentation::shared::dates::{problem, Range};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::dates::DayControl;
use crate::presentation::shared::{labeled, Ctl};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `date` control.
    Date: "date"
}

impl ControlView for Date {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { DayControl { options: f.control_options, value, onchange, testid, disabled, label } })
    }

    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        let (min, max) = Range::of(&f.control_options);
        problem("day", text, &min, &max, &f.title())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("date", "dateTime", serde_json::json!("2026-01-31T00:00:00+00:00"))
    }
}
