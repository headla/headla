//! The right panel of the project settings (issue #351): when the settings were last changed and by whom, the version of the
//! server and whether sending email is set up. A fact the reader may not read (the log, the list of people) says "Unknown" and the
//! other facts still show (issue #423); the version is left out for a reader the server does not tell it (issue #1374).

use crate::app::state::{use_fresh, AppState};
use crate::components::{facts_panel, load_failed, log_time};
use crate::features::activity::api as activity_api;
use crate::features::activity::{who, Logged};
use crate::features::settings::api as settings_api;
use crate::features::settings::pages::settings::summary::email_fact;
use crate::features::users::api as users_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::settings::Settings;
use headla_wire::users::User;

/// What the panel reads of the settings.
#[derive(Clone, PartialEq, Default)]
pub struct SettingsFacts {
    pub settings: Settings,
    /// The log's latest change of the project settings.
    pub changed: Logged,
    /// The version of the server, when this person may know it (issue #1374).
    pub version: Option<String>,
    /// The people, to name who made the change; None when the list could not be read.
    pub users: Option<Vec<User>>,
}

async fn load(st: AppState) -> Result<SettingsFacts, String> {
    Ok(SettingsFacts {
        settings: settings_api::all(st).await?,
        changed: Logged::ask(
            st,
            activity_api::latest_change(st, "settings", "project", "update"),
        )
        .await,
        version: settings_api::server_version(st).await.ok().flatten(),
        users: users_api::known(st).await,
    })
}

/// The rows of the panel: when the settings last changed and by whom, then the server version when it is there. The saved values are not repeated here,
/// because the form beside the panel shows them; the sending-email status is the one fact the Project tab does not show, so it follows.
/// `when` formats a time of the log.
pub fn rows(f: &SettingsFacts, when: impl Fn(&str) -> String) -> Vec<(String, String)> {
    let unknown = || t!("shell-panel-unknown");
    let (changed, by) = match &f.changed {
        Logged::At(e) => (
            when(&e.timestamp),
            e.user
                .as_deref()
                .map_or_else(unknown, |u| who(f.users.as_deref(), u)),
        ),
        Logged::Never => (t!("shell-panel-never"), unknown()),
        Logged::Unknown => (unknown(), unknown()),
    };
    let mut rows = vec![
        (t!("shell-panel-last-changed"), changed),
        (t!("shell-panel-changed-by"), by),
    ];
    rows.extend(
        f.version
            .clone()
            .map(|v| (t!("shell-panel-server-version"), v)),
    );
    rows.extend(email_fact(&f.settings));
    rows
}

/// The panel of the project settings page. A failed load says so in words; the error itself goes to the console, not the page.
#[component]
pub fn SettingsPanel() -> Element {
    let data = use_fresh(load);
    let shown = facts_panel(data.read().as_ref(), failed, |f| {
        (t!("settings-summary-title"), rows(f, log_time))
    });
    shown
}

/// What the panel says when the settings could not be loaded; the error goes to the console.
fn failed(err: &str) -> String {
    load_failed("settings-panel", err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_starts_with_the_last_change_and_its_author_and_ends_with_the_server_version() {
        let f = SettingsFacts {
            version: Some("1.2.3".into()),
            changed: Logged::Never,
            ..SettingsFacts::default()
        };
        let rows = rows(&f, |s| s.to_string());
        assert_eq!(
            rows[0],
            (t!("shell-panel-last-changed"), t!("shell-panel-never"))
        );
        assert_eq!(
            rows[1],
            (t!("shell-panel-changed-by"), t!("shell-panel-unknown"))
        );
        assert_eq!(rows[2], (t!("shell-panel-server-version"), "1.2.3".into()));
    }

    #[test]
    fn a_reader_the_server_does_not_tell_its_version_gets_no_row_for_it() {
        let rows = rows(&SettingsFacts::default(), |s| s.to_string());
        assert!(rows.iter().all(|r| r.0 != t!("shell-panel-server-version")));
    }

    #[test]
    fn the_saved_values_the_form_shows_are_not_repeated() {
        let f = SettingsFacts {
            settings: Settings {
                project_name: Some("Headla Demo".into()),
                password_min_length: Some(15),
                ..Settings::default()
            },
            ..SettingsFacts::default()
        };
        let rows = rows(&f, |s| s.to_string());
        assert!(rows.iter().all(|r| r.0 != t!("common-project-name")));
        assert!(rows.iter().all(|r| r.1 != "Headla Demo"));
    }

    #[test]
    fn the_sending_email_status_ends_the_panel_when_the_mail_host_may_be_read() {
        // Issue #423: the row was picked by comparing translated labels, and no test held it.
        let set_up = SettingsFacts {
            settings: Settings {
                smtp_host: Some("smtp.example.com".into()),
                ..Settings::default()
            },
            ..SettingsFacts::default()
        };
        let rows = rows(&set_up, |s| s.to_string());
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[2],
            (
                t!("settings-summary-email"),
                t!("settings-summary-email-on")
            )
        );
        assert_eq!(
            super::rows(&SettingsFacts::default(), |s| s.to_string()).len(),
            2
        );
    }

    #[test]
    fn a_reader_without_the_log_or_the_people_sees_unknown_not_never_or_a_removed_user() {
        let refused = rows(&SettingsFacts::default(), |s| s.to_string());
        assert_eq!(rows_value(&refused, 0), t!("shell-panel-unknown"));
        let entry = headla_wire::activity::Entry {
            id: 1,
            action: "update".into(),
            user: Some("u1".into()),
            timestamp: "2026-12-02T16:35:00.000Z".into(),
            collection: "settings".into(),
            item: "project".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: None,
        };
        let f = SettingsFacts {
            changed: Logged::At(Box::new(entry)),
            ..SettingsFacts::default()
        };
        let rows = rows(&f, |s| s.to_string());
        assert_eq!(rows_value(&rows, 1), t!("shell-panel-unknown"));
    }

    #[test]
    fn a_failed_load_says_so_in_words_and_never_shows_the_error() {
        // Review of issue #423: the panel showed the raw error of the server.
        let said = failed("500 Internal Server Error: relation headla_settings");
        assert_eq!(said, t!("shell-panel-load-failed"));
        assert!(!said.contains("500") && !said.contains("headla_settings"));
    }

    fn rows_value(rows: &[(String, String)], i: usize) -> String {
        rows.get(i).map(|r| r.1.clone()).unwrap_or_default()
    }
}
