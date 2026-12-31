//! The project's settings: name, default language and default time zone (issue #109), and the password rules (for those who may see them). They are edited in the
//! one draft of the page (`draft.rs`); this file says what counts as a change and draws the fields.

use super::draft::Draft;
use super::section::Setting;
use crate::components::{Checkbox, SelectField, TextField};
use crate::i18n::{languages, t};
use dioxus::prelude::*;
use headla_wire::settings::{Settings, SettingsChange};

/// What changed between the saved settings and the form: only those fields. The shortest password and the breach check are left
/// alone when the person may not see them (the saved settings do not hold them) or has not typed a number.
pub fn changes(
    saved: &Settings,
    name: &str,
    language: &str,
    (min, breach): (&str, bool),
) -> SettingsChange {
    let differs = |now: &Option<String>, typed: &str| {
        (now.as_deref() != Some(typed)).then(|| typed.to_string())
    };
    let typed_min = min.trim().parse::<u32>().ok();
    SettingsChange {
        settings: Settings {
            project_name: differs(&saved.project_name, name.trim()),
            default_language: differs(&saved.default_language, language.trim()),
            password_min_length: saved
                .password_min_length
                .zip(typed_min)
                .filter(|(now, typed)| now != typed)
                .map(|(_, typed)| typed),
            check_breached_passwords: saved
                .check_breached_passwords
                .filter(|now| *now != breach)
                .map(|_| breach),
            ..Settings::default()
        },
        ..SettingsChange::default()
    }
}

/// The value of the choice "each person's browser" (no default time zone).
const BROWSER: &str = "browser";

/// The default time zone when it changed: `typed` is a zone or `BROWSER`; only when the person may read it (the saved settings hold
/// it).
pub fn zone_change(saved: &Settings, typed: &str) -> Settings {
    let wanted = Some(typed.to_string()).filter(|z| z != BROWSER && !z.is_empty());
    Settings {
        default_time_zone: saved
            .default_time_zone
            .as_ref()
            .filter(|now| **now != wanted)
            .map(|_| wanted),
        ..Settings::default()
    }
}

/// The zones to choose for the default: each person's browser, then every zone.
fn zone_options() -> Vec<(String, String)> {
    let mut all = vec![(
        BROWSER.to_string(),
        t!("settings-settings-time-zone-browser"),
    )];
    all.extend(crate::i18n::zone::options());
    all
}

/// The languages to choose for the default: every language of the admin, each in its own language; a saved value the admin has no
/// language for stays in the list as it is, so opening the page never changes it.
pub fn language_options(current: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = languages::all()
        .into_iter()
        .map(|l| (l.tag, l.name))
        .collect();
    if !current.is_empty() && !all.iter().any(|(tag, _)| tag == current) {
        all.push((current.to_string(), current.to_string()));
    }
    all
}

/// The project's own settings: its name and the language new accounts start in.
#[component]
pub fn ProjectFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let d = draft.read().clone();
    rsx! {
        div { class: "stack",
            Setting { key_name: "project_name",
                TextField {
                    label: t!("common-project-name"), value: d.name, oninput: move |v| draft.write().name = v, testid: "project-input",
                    description: t!("settings-help-name"),
                }
            }
            Setting { key_name: "default_language",
                SelectField {
                    label: t!("settings-settings-default-language"), value: d.language.clone(), options: language_options(&d.language),
                    onchange: move |v: String| draft.write().language = v, testid: "language-input",
                    description: t!("settings-settings-default-language-help"),
                }
            }
            Setting { key_name: "default_time_zone",
                SelectField {
                    label: t!("settings-settings-default-time-zone"),
                    value: if d.zone.is_empty() { BROWSER.to_string() } else { d.zone.clone() }, options: zone_options(),
                    onchange: move |v: String| draft.write().zone = v, testid: "time-zone-input",
                    description: t!("settings-settings-default-time-zone-help"),
                }
            }
        }
    }
}

/// The password rules, for those who may see them.
#[component]
pub fn PasswordFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let d = draft.read().clone();
    rsx! {
        div { class: "stack",
            Setting { key_name: "password_min_length",
                TextField {
                    label: t!("settings-settings-shortest-password"), value: d.min_length, kind: "number",
                    oninput: move |v| draft.write().min_length = v, testid: "password-length-input",
                    description: t!("settings-settings-new-passwords-of-accounts-without"), suffix: t!("settings-unit-characters"),
                }
            }
            Setting { key_name: "check_breached_passwords",
                Checkbox {
                    label: t!("common-refuse-leaked-passwords"),
                    checked: d.breach, testid: "breached-check-input", onchange: move |on: bool| draft.write().breach = on,
                }
                div { class: "description", {t!("common-refuse-leaked-passwords-help")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Settings {
        Settings {
            project_name: Some("Headla Demo".into()),
            default_language: Some("en".into()),
            password_min_length: Some(15),
            check_breached_passwords: Some(false),
            ..Settings::default()
        }
    }

    fn body(c: &SettingsChange) -> serde_json::Value {
        serde_json::to_value(c).unwrap_or_default()
    }

    #[test]
    fn the_default_language_is_chosen_from_the_languages_of_the_admin() {
        let names: Vec<String> = language_options("en").into_iter().map(|(_, n)| n).collect();
        for name in ["English", "العربية"] {
            assert!(
                names.iter().any(|n| n == name),
                "{name} is not in {names:?}"
            );
        }
        assert_eq!(names.len(), 2);
        // A saved language the admin does not have stays, so opening the page changes nothing.
        let kept = language_options("pt-BR");
        assert_eq!(
            kept.last(),
            Some(&("pt-BR".to_string(), "pt-BR".to_string()))
        );
        assert_eq!(language_options("").len(), 2);
    }

    #[test]
    fn only_what_changed_is_sent() {
        let same = changes(&saved(), "Headla Demo", "en", ("15", false));
        assert!(same.is_empty());
        let name = changes(&saved(), "Shop", "en", ("15", false));
        assert_eq!(body(&name), serde_json::json!({"project_name": "Shop"}));
        let many = changes(&saved(), "Headla Demo", " de ", ("20", true));
        assert_eq!(
            body(&many),
            serde_json::json!({"default_language": "de", "password_min_length": 20,
                               "check_breached_passwords": true})
        );
    }

    #[test]
    fn the_default_time_zone_is_sent_only_when_it_changed_and_browser_is_none() {
        let berlin = Settings {
            default_time_zone: Some(Some("Europe/Berlin".into())),
            ..saved()
        };
        assert_eq!(zone_change(&berlin, "Europe/Berlin"), Settings::default());
        assert_eq!(
            body(&SettingsChange {
                settings: zone_change(&berlin, "Asia/Yangon"),
                ..SettingsChange::default()
            }),
            serde_json::json!({"default_time_zone": "Asia/Yangon"})
        );
        assert_eq!(zone_change(&berlin, BROWSER).default_time_zone, Some(None));
        let none = Settings {
            default_time_zone: Some(None),
            ..saved()
        };
        assert_eq!(zone_change(&none, BROWSER), Settings::default());
        assert_eq!(
            zone_change(&saved(), "Asia/Yangon"),
            Settings::default(),
            "not readable: left alone"
        );
    }

    #[test]
    fn the_private_option_is_left_alone_when_it_is_not_there_or_not_a_number() {
        let public = Settings {
            project_name: Some("A".into()),
            default_language: Some("en".into()),
            ..Settings::default()
        };
        assert!(changes(&public, "A", "en", ("", false)).is_empty());
        assert!(changes(&public, "A", "en", ("20", true)).is_empty());
        assert!(changes(&saved(), "Headla Demo", "en", ("abc", false)).is_empty());
    }
}
