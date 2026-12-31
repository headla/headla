//! The `datetime` control (admin half): a day and a time.

use crate::app::state::FieldInfo;
use crate::presentation::shared::dates::{problem, Range};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::dates::StampControl;
use crate::presentation::shared::{labeled, Ctl};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `datetime` control.
    DateTime: "datetime"
}

impl ControlView for DateTime {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { StampControl { options: f.control_options, value, onchange, testid, disabled, label } })
    }

    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        let (min, max) = Range::of(&f.control_options);
        problem("stamp", text, &min, &max, &f.title())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("datetime", "dateTime", serde_json::json!("2026-01-31T09:30:00+00:00"))
    }
}
