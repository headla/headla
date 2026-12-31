//! The account lock: how many failed sign-ins lock an account, and for how many minutes (issue #283). The server enforces it and
//! checks the numbers; this only edits the settings, as the session limits do.

use super::draft::Draft;
use super::section::{NumberSetting, NumberSettings};
use crate::i18n::key;
use dioxus::prelude::*;
use headla_wire::settings::{Settings, SettingsChange};

/// The two settings (test ids `lock-failures-input`, `lock-minutes-input`).
const FIELDS: [NumberSetting; 2] = [
    NumberSetting {
        key: "account_lock_failures",
        testid: "lock-failures-input",
        label: key!("settings-settings-lock-failures"),
        help: key!("settings-settings-lock-failures-help"),
        unit: key!("settings-unit-failed-sign-ins"),
    },
    NumberSetting {
        key: "account_lock_minutes",
        testid: "lock-minutes-input",
        label: key!("settings-settings-lock-minutes"),
        help: key!("settings-settings-lock-minutes-help"),
        unit: key!("settings-unit-minutes"),
    },
];

/// What changed between the saved settings and the typed values: only the settings this person may read (the saved
/// settings hold them) and only those that differ. A number goes as a number; anything else, an empty box too, goes as
/// typed, so the server refuses it with its message instead of the old value staying without a word (review of #412).
pub fn changes(saved: &Settings, typed: &[String; 2]) -> SettingsChange {
    let mut settings = Settings::default();
    for (i, field) in FIELDS.iter().enumerate() {
        let Some(now) = [saved.account_lock_failures, saved.account_lock_minutes][i] else {
            continue;
        };
        let text = typed[i].trim();
        match text.parse::<u32>() {
            Ok(n) if n == now => {}
            Ok(n) if i == 0 => settings.account_lock_failures = Some(n),
            Ok(n) => settings.account_lock_minutes = Some(n),
            Err(_) => {
                settings.other.insert(field.key.to_string(), text.into());
            }
        }
    }
    SettingsChange {
        settings,
        ..SettingsChange::default()
    }
}

/// The two lock settings.
#[component]
pub fn LockFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let typed = draft.read().lock.to_vec();
    rsx! { NumberSettings { fields: &FIELDS, typed, oninput: move |(i, v): (usize, String)| draft.write().lock[i] = v } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Settings {
        Settings {
            account_lock_failures: Some(10),
            account_lock_minutes: Some(15),
            ..Settings::default()
        }
    }

    #[test]
    fn only_a_changed_number_is_sent() {
        let typed = ["10".to_string(), " 20 ".to_string()];
        let body = serde_json::to_value(changes(&saved(), &typed));
        assert_eq!(
            body.unwrap_or_default(),
            serde_json::json!({"account_lock_minutes": 20})
        );
        assert!(changes(&saved(), &["10".into(), "15".into()]).is_empty());
    }

    #[test]
    fn a_value_that_is_not_a_number_is_sent_as_typed_so_the_server_refuses_it() {
        let typed = ["x".to_string(), " -1 ".to_string()];
        let body = serde_json::to_value(changes(&saved(), &typed));
        assert_eq!(
            body.unwrap_or_default(),
            serde_json::json!({"account_lock_failures": "x", "account_lock_minutes": "-1"})
        );
        let emptied = serde_json::to_value(changes(&saved(), &["".into(), "15".into()]));
        assert_eq!(
            emptied.unwrap_or_default(),
            serde_json::json!({"account_lock_failures": ""}),
            "an emptied box is a change too"
        );
    }

    #[test]
    fn a_setting_this_person_may_not_read_is_never_sent() {
        assert!(changes(&Settings::default(), &["x".into(), "20".into()]).is_empty());
    }
}
