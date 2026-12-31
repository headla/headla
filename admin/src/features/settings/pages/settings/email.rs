//! The email settings: the SMTP server messages are sent through, the from address and a "Send test email" button. The password is
//! write-only: the page only says whether one is saved. Messages are sent by background workers, never inside a request.

use super::draft::Draft;
use super::section::Setting;
use crate::app::state::{AppState, Rights, Writes};
use crate::components::{SelectField, TextField};
use crate::features::settings::api as settings_api;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::MAIL_FIELDS;
use headla_wire::settings::{Settings, SettingsChange};

/// The security choices: (value, label).
fn security_options() -> Vec<(String, String)> {
    [
        ("starttls", "STARTTLS (usually port 587)"),
        ("tls", "TLS (usually port 465)"),
        ("none", &t!("settings-settings-none-not-encrypted-only-for")),
    ]
    .iter()
    .map(|(v, l)| (v.to_string(), l.to_string()))
    .collect()
}

/// What the email form holds, as typed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct MailForm {
    pub host: String,
    pub port: String,
    pub security: String,
    pub username: String,
    pub from: String,
}

/// What changed between the saved settings and the form: only those fields. A password is sent only when one was typed.
pub fn changes(saved: &Settings, form: &MailForm, password: &str) -> SettingsChange {
    let differs = |now: &Option<String>, typed: &str| {
        let typed = typed.trim();
        (now.as_deref().unwrap_or("") != typed).then(|| typed.to_string())
    };
    let port = form.port.trim();
    let saved_port = saved.smtp_port.map(|p| p.to_string()).unwrap_or_default();
    SettingsChange {
        settings: Settings {
            smtp_host: differs(&saved.smtp_host, &form.host),
            smtp_port: (saved_port != port).then(|| port.parse().ok()).flatten(),
            smtp_security: differs(&saved.smtp_security, &form.security),
            smtp_username: differs(&saved.smtp_username, &form.username),
            mail_from: differs(&saved.mail_from, &form.from),
            ..Settings::default()
        },
        smtp_password: (!password.is_empty()).then(|| password.to_string()),
    }
}

/// Queue a test email to `to` (empty = the signed-in person).
fn send_test(st: AppState, to: String) {
    spawn(async move {
        match settings_api::send_test(st, &to).await {
            Ok(sent_to) => st.notify(
                t!(
                    "settings-settings-test-email-queued-for-if",
                    sent_to = isolate(&sent_to)
                ),
                false,
            ),
            Err(e) => st.notify(e, true),
        }
    });
}

/// Whether a password is saved, in words (the password itself is never sent back); how to replace it only in a box that is open.
fn password_hint(saved: &Settings, locked: bool) -> String {
    match (saved.smtp_password_set.unwrap_or(false), locked) {
        (true, false) => t!("settings-settings-password-is-saved-type-here"),
        (true, true) => t!("settings-settings-password-is-saved"),
        (false, _) => t!("settings-settings-no-password-is-saved"),
    }
}

/// The mail server, the sender and the test email. `saved` says whether a password is already kept.
#[component]
pub fn EmailFields(saved: Settings, draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let st = use_context::<AppState>();
    let d = draft.read().clone();
    let m = d.mail.clone();
    let below = st.below_administrator();
    // An example in a box that is only read would look like the saved value.
    let example = |text: String| if below { String::new() } else { text };
    rsx! {
        if below {
            p { class: "settings-legend settings-email-note", "data-testid": "email-administrator-only", {t!("settings-email-administrator-only")} }
        }
        div { class: "grid-2",
            Setting { key_name: "smtp_host",
                TextField { label: t!("settings-settings-server"), value: m.host, placeholder: example("smtp.example.com".into()), testid: "smtp-host",
                    description: t!("settings-help-host"), oninput: move |v| draft.write().mail.host = v }
            }
            Setting { key_name: "smtp_port",
                TextField { label: t!("settings-settings-port"), value: m.port, kind: "number", testid: "smtp-port",
                    description: t!("settings-help-port"), oninput: move |v| draft.write().mail.port = v }
            }
            Setting { key_name: "smtp_security",
                SelectField { label: t!("settings-settings-security"), value: m.security, options: security_options(), testid: "smtp-security",
                    description: t!("settings-help-security"), onchange: move |v| draft.write().mail.security = v }
            }
            Setting { key_name: "smtp_username",
                TextField { label: t!("settings-settings-user-name"), value: m.username, testid: "smtp-username",
                    description: t!("settings-help-username"), oninput: move |v| draft.write().mail.username = v }
            }
            Setting { key_name: "smtp_password",
                TextField { label: t!("common-password"), value: d.password, kind: "password", disabled: below, description: password_hint(&saved, below), testid: "smtp-password",
                    oninput: move |v| draft.write().password = v }
            }
            Setting { key_name: "mail_from",
                TextField { label: t!("settings-settings-from-address"), value: m.from, placeholder: example(t!("settings-settings-team-team-example-com")), testid: "mail-from",
                    description: t!("settings-help-from"), oninput: move |v| draft.write().mail.from = v }
            }
        }
        div { class: "divider" }
        if can_test(&Rights::changes(&st, "headla:settings")) { TestEmail {} }
    }
}

/// May the viewer send a test email? Not with a list that leaves out a mail setting: the server asks for every one of `MAIL_FIELDS`.
fn can_test(writes: &Writes) -> bool {
    MAIL_FIELDS.iter().all(|f| writes.field(f))
}

/// The address to send a test email to and the button.
#[component]
fn TestEmail() -> Element {
    let st = use_context::<AppState>();
    let mut to = use_signal(String::new);
    rsx! {
        div { class: "row", style: "align-items:flex-end",
            div { class: "field-narrow",
                TextField { label: t!("settings-settings-send-test-email-to"), value: to(), kind: "email", placeholder: t!("settings-settings-your-own-address-if-left"), testid: "test-email-to", oninput: move |v| to.set(v) }
            }
            button { class: "btn btn-default", "data-testid": "send-test-email", onclick: move |_| send_test(st, to()), {t!("settings-settings-send-test-email")} }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::section::shut;
    use super::*;

    /// Saved mail settings; the tests of the whole draft (`draft_tests.rs`) start from them too.
    pub(in crate::features::settings) fn saved() -> Settings {
        Settings {
            smtp_host: Some("smtp.example.com".into()),
            smtp_port: Some(587),
            smtp_security: Some("starttls".into()),
            smtp_username: Some("mailer".into()),
            smtp_password_set: Some(true),
            mail_from: Some("team@example.com".into()),
            ..Settings::default()
        }
    }

    fn form(host: &str, port: &str) -> MailForm {
        MailForm {
            host: host.into(),
            port: port.into(),
            security: "starttls".into(),
            username: "mailer".into(),
            from: "team@example.com".into(),
        }
    }

    fn body(c: &SettingsChange) -> serde_json::Value {
        serde_json::to_value(c).unwrap_or_default()
    }

    // Closest test: `only_what_changed_is_sent` below, which reads the form; this reads the grant for the button and the picture button.
    #[test]
    fn a_limited_grant_is_offered_the_test_email_only_with_every_mail_setting() {
        assert!(can_test(&Writes::default()));
        assert!(can_test(&Writes::only(&MAIL_FIELDS)));
        // Every mail setting of the server counts, so a new one closes the button to a list without it (issue #1480).
        for left_out in MAIL_FIELDS {
            let rest: Vec<&str> = MAIL_FIELDS.into_iter().filter(|f| *f != left_out).collect();
            assert!(!can_test(&Writes::only(&rest)), "without {left_out}");
        }
        assert!(!can_test(&Writes::only(&["project_name"])));
        // The same lists close the picture address, so its "default artwork" button is locked with it.
        assert!(shut(&Writes::only(&["project_name"]), "signin_image_url"));
        assert!(!shut(
            &Writes::only(&["signin_image_url"]),
            "signin_image_url"
        ));
    }

    #[test]
    fn only_what_changed_is_sent() {
        assert!(changes(&saved(), &form("smtp.example.com", "587"), "").is_empty());
        let moved = changes(&saved(), &form(" mail.example.com ", "465"), "");
        assert_eq!(
            body(&moved),
            serde_json::json!({"smtp_host": "mail.example.com", "smtp_port": 465})
        );
    }

    #[test]
    fn a_port_that_is_not_a_number_is_not_sent() {
        assert!(changes(&saved(), &form("smtp.example.com", "abc"), "").is_empty());
    }

    #[test]
    fn a_password_is_sent_only_when_typed_and_never_taken_from_the_saved_settings() {
        let none = changes(&saved(), &form("smtp.example.com", "587"), "");
        assert!(body(&none).get("smtp_password").is_none());
        let typed = changes(&saved(), &form("smtp.example.com", "587"), "hunter2");
        assert_eq!(
            body(&typed),
            serde_json::json!({"smtp_password": "hunter2"})
        );
        assert_eq!(
            password_hint(&saved(), false),
            "A password is saved. Type here to replace it."
        );
        // A box that is only read does not ask to type in it (issue #1850).
        assert_eq!(password_hint(&saved(), true), "A password is saved.");
    }
}
