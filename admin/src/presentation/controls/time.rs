//! The `time` control (admin half): a time of day (saved on 1970-01-01).

use crate::app::state::FieldInfo;
use crate::presentation::shared::dates::{problem, Range};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::dates::ClockControl;
use crate::presentation::shared::{labeled, Ctl};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `time` control.
    Time: "time"
}

impl ControlView for Time {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, label, .. } = c.clone();
        labeled(c, rsx! { ClockControl { options: f.control_options, value, onchange, testid, disabled, label } })
    }

    fn problem(&self, f: &FieldInfo, text: &str) -> Option<String> {
        let (min, max) = Range::of(&f.control_options);
        problem("time", text, &min, &max, &f.title())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("time", "dateTime", serde_json::json!("1970-01-01T09:30:00+00:00"))
    }
}
