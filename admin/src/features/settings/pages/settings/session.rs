//! The sign-in session limits: how long a session may sit idle, how long it may last in all and how long one without "keep me signed
//! in" lasts (OWASP Session Management Cheat Sheet, "Session Expiration"). The server enforces the limits; this only edits the settings.

use super::draft::Draft;
use super::section::{NumberSetting, NumberSettings};
use crate::i18n::key;
use dioxus::prelude::*;
use headla_wire::settings::{Settings, SettingsChange};

/// The three settings (test ids `session-idle-input`, `session-absolute-input`, `session-short-input`).
const FIELDS: [NumberSetting; 3] = [
    NumberSetting {
        key: "session_idle_hours",
        testid: "session-idle-input",
        label: key!("settings-settings-idle-timeout-hours"),
        help: key!("settings-settings-session-that-is-not-used"),
        unit: key!("settings-unit-hours"),
    },
    NumberSetting {
        key: "session_absolute_days",
        testid: "session-absolute-input",
        label: key!("settings-settings-longest-session-days"),
        help: key!("settings-settings-session-ends-this-long-after"),
        unit: key!("settings-unit-days"),
    },
    NumberSetting {
        key: "session_unremembered_hours",
        testid: "session-short-input",
        label: key!("settings-settings-longest-session-without-keep-me"),
        help: key!("settings-settings-for-people-who-did-not"),
        unit: key!("settings-unit-hours"),
    },
];

/// What changed between the saved settings and the typed values: only those fields, and only numbers (anything else is left for the
/// server to refuse or is ignored while empty).
pub fn changes(saved: &Settings, typed: &[String; 3]) -> SettingsChange {
    let differs = |now: Option<u32>, text: &str| {
        let new = text.trim().parse::<u32>().ok()?;
        now.filter(|now| *now != new).map(|_| new)
    };
    SettingsChange {
        settings: Settings {
            session_idle_hours: differs(saved.session_idle_hours, &typed[0]),
            session_absolute_days: differs(saved.session_absolute_days, &typed[1]),
            session_unremembered_hours: differs(saved.session_unremembered_hours, &typed[2]),
            ..Settings::default()
        },
        ..SettingsChange::default()
    }
}

/// The three session limits.
#[component]
pub fn SessionFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let typed = draft.read().session.to_vec();
    rsx! { NumberSettings { fields: &FIELDS, typed, oninput: move |(i, v): (usize, String)| draft.write().session[i] = v } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Settings {
        Settings {
            session_idle_hours: Some(24),
            session_absolute_days: Some(30),
            session_unremembered_hours: Some(12),
            ..Settings::default()
        }
    }

    fn typed(a: &str, b: &str, c: &str) -> [String; 3] {
        [a.into(), b.into(), c.into()]
    }

    #[test]
    fn only_what_changed_is_sent() {
        assert!(changes(&saved(), &typed("24", "30", "12")).is_empty());
        let body = serde_json::to_value(changes(&saved(), &typed("2", " 30 ", "1")));
        assert_eq!(
            body.unwrap_or_default(),
            serde_json::json!({"session_idle_hours": 2, "session_unremembered_hours": 1})
        );
    }

    #[test]
    fn a_value_that_is_not_a_number_or_a_setting_that_is_not_there_is_left_alone() {
        assert!(changes(&saved(), &typed("abc", "", "-1")).is_empty());
        let public = Settings {
            project_name: Some("A".into()),
            ..Settings::default()
        };
        assert!(changes(&public, &typed("2", "3", "4")).is_empty());
    }
}
