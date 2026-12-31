//! Your time zone (issue #109): the zone times are shown in, from the zones of the IANA time zone database or "the project's default"
//! (else this browser's zone). It is saved with the account, so it follows the person to every browser, and every time on the screen
//! is drawn again in it.

use crate::app::state::{project_zone, AppState};
use crate::components::SelectField;
use crate::i18n::{isolate, t, zone};
use dioxus::prelude::*;

/// The value of the choice "the project's default" (else the browser's zone).
const DEFAULT: &str = "default";

/// The choices: the default, named with the zone it stands for, then every zone.
fn options(project: Option<&str>, browser: &str) -> Vec<(String, String)> {
    let first = match project {
        Some(zone) => t!(
            "users-account-time-zone-project",
            zone = isolate(&zone::label(zone))
        ),
        None => t!(
            "users-account-time-zone-browser",
            zone = isolate(&zone::label(browser))
        ),
    };
    let mut all = vec![(DEFAULT.to_string(), first)];
    all.extend(zone::options());
    all
}

#[component]
pub fn TimeZoneCard() -> Element {
    let st = use_context::<AppState>();
    let chosen = st
        .me
        .read()
        .as_ref()
        .and_then(|m| m.preferences.time_zone.clone())
        .unwrap_or_else(|| DEFAULT.to_string());
    let browser = crate::platform::time::zone_name();
    rsx! {
        div { class: "card", "data-testid": "time-zone-card",
            h3 { class: "card-title", {t!("users-account-time-zone-title")} }
            p { class: "dimmed", style: "margin-top:0", {t!("users-account-time-zone-about")} }
            div { class: "field-narrow",
                SelectField {
                    label: t!("users-account-time-zone-label"), value: chosen, options: options(project_zone().as_deref(), &browser),
                    testid: "account-time-zone",
                    onchange: move |v: String| st.choose_zone((v != DEFAULT).then_some(v)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // New: the language card has no unit test to extend; its choices are checked by the self-test step `languages`.
    use super::*;

    #[test]
    fn the_first_choice_names_the_zone_it_stands_for() {
        let project = options(Some("Europe/Berlin"), "Asia/Yangon");
        assert_eq!(
            project[0],
            (
                DEFAULT.to_string(),
                "Project default: Berlin (UTC)".to_string()
            )
        );
        let browser = options(None, "America/New_York");
        assert_eq!(browser[0].1, "This browser's zone: New York (UTC)");
        assert!(browser.iter().any(|(v, _)| v == "Asia/Yangon"));
    }
}
