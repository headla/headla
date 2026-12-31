//! Settings (issue #106): sections with a row of them above the form (Project, Security, Email, Files, Sign-in, API examples; the one that is
//! current is marked; a person's own account is not project setup and has its own page, reached from the header: review of issue #343), one line of help for each setting, a mark on the settings anyone may read (explained once), and one save bar that
//! comes only when something changed. The state of the server is a page of its own (`pages/server`, issue #341), linked from the header; the examples of the API are
//! in the System section and on the API tokens page.

mod account;
mod appearance;
mod draft;
mod email;
mod files;
mod lock;
mod project;
mod section;
mod session;
pub(crate) mod summary;

use crate::app::state::{AppState, Rights};
use crate::components::{ApiExampleList, CodeWords, ErrorAlert, Loader, PageHead, WarningAlert};
use crate::features::settings::api as settings_api;
use crate::i18n::t;
use account::ProvidersCard;
use appearance::SigninFields;
use dioxus::prelude::*;
use draft::Draft;
use email::EmailFields;
use files::FileFields;
use headla_wire::settings::Settings;
use lock::LockFields;
use project::{PasswordFields, ProjectFields};
use section::{SaveBar, Section, SectionList};
use session::SessionFields;

/// The sections this person has, as (id, title): what they may not read is not offered.
fn sections(saved: &Settings, can_edit: bool) -> Vec<(String, String)> {
    let mut all = vec![("project", t!("settings-settings-project"))];
    if saved.password_min_length.is_some() {
        all.push(("security", t!("settings-settings-security")));
    }
    if saved.smtp_host.is_some() {
        all.push(("email", t!("common-email")));
    }
    if saved.keep_camera_data.is_some() {
        all.push(("files", t!("settings-section-files")));
    }
    if can_edit && saved.signin_image_side.is_some() {
        all.push(("signin", t!("settings-section-signin")));
    }
    all.push(("system", t!("settings-section-system")));
    all.into_iter().map(|(i, t)| (i.to_string(), t)).collect()
}

#[component]
pub fn SettingsPage() -> Element {
    let st = use_context::<AppState>();
    let saved = use_resource(move || async move {
        let _ = (st.version)();
        settings_api::all(st).await
    });
    let loaded = match &*saved.read() {
        None => {
            return rsx! { PageHead { icon: "sliders-horizontal", title: t!("settings-hub-project-settings") } Loader {} }
        }
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok(v)) => v.clone(),
    };
    rsx! { SettingsForm { key: "{loaded:?}", saved: loaded } }
}

/// The page for one reading of the settings: the draft starts from it and is made again when they are read again.
#[component]
fn SettingsForm(saved: Settings) -> Element {
    let st = use_context::<AppState>();
    let can_edit = st.may_on("headla:settings", "update");
    let draft = use_signal(|| Draft::from_saved(&saved));
    let whole = Rights::changes(&st, "headla:settings").whole();
    let list = sections(&saved, can_edit);
    let has = |id: &str| list.iter().any(|(i, _)| i == id);
    rsx! {
        // Server status has its own entry in the System group of the hub (issue #342), so the header needs no link to it.
        PageHead { icon: "sliders-horizontal", title: t!("settings-hub-project-settings"), subtitle: t!("settings-settings-project-details-system-status-and") }
        div { class: "settings-layout",
            SectionList { sections: list.clone() }
            div { class: "settings-body",
                if let Some(warning) = saved.secret_warning.clone().filter(|_| can_edit) {
                    WarningAlert { title: t!("settings-secret-warning-title"), testid: "secret-warning",
                        // The sentence of the server's start, in the server's language.
                        span { lang: "en", dir: "auto", CodeWords { text: warning } }
                    }
                }
                // What the mark "Public" on a setting means, said once.
                p { class: "settings-legend", "data-testid": "public-legend",
                    span { class: "badge outline setting-badge-legend", {t!("settings-public-badge")} }
                    {t!("settings-public-legend")}
                }
                // Nothing on the page saves by itself: say where Save is before anything changed (issue #341).
                p { class: "settings-legend", "data-testid": "save-hint", {t!("settings-save-hint")} }
                // A grant limited to some fields locks the other settings; say so once (issue #1249).
                if !whole {
                    p { class: "settings-legend", "data-testid": "settings-fields-limited", {t!("settings-fields-limited")} }
                }
                Section { id: "project", title: t!("settings-settings-project"), help: t!("settings-help-project"), testid: "project-card",
                    ProjectFields { draft }
                }
                if has("security") {
                    Section { id: "security", title: t!("settings-settings-security"), help: t!("settings-help-security-section"), testid: "session-card",
                        PasswordFields { draft }
                        div { class: "divider" }
                        SessionFields { draft }
                        div { class: "divider" }
                        LockFields { draft }
                    }
                }
                if has("email") {
                    Section { id: "email", title: t!("common-email"), help: t!("settings-settings-invites-password-resets-and-sign"), testid: "email-card",
                        EmailFields { saved: saved.clone(), draft }
                    }
                }
                if has("files") {
                    Section { id: "files", title: t!("settings-section-files"), help: t!("settings-help-files"), testid: "files-card",
                        FileFields { draft }
                    }
                }
                if has("signin") {
                    Section { id: "signin", title: t!("settings-section-signin"), help: t!("settings-settings-picture-beside-sign-in-form"), testid: "appearance-card",
                        SigninFields { draft }
                        // The sign-in providers are no field a list can name, so a limited grant does not reach them (issue #1140).
                        if can_edit && whole {
                            div { class: "divider" }
                            ProvidersCard {}
                        }
                    }
                }
                // The examples of the API; the state of the server is the page Server status of the hub (issue #341).
                Section { id: "system", title: t!("settings-section-system"), help: t!("settings-help-system"), testid: "system-card",
                    ApiExampleList {}
                }
            }
        }
        SaveBar { saved: saved.clone(), draft }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(saved: &Settings, can_edit: bool) -> Vec<String> {
        sections(saved, can_edit)
            .into_iter()
            .map(|(i, _)| i)
            .collect()
    }

    #[test]
    fn the_sections_are_the_ones_of_the_issue_and_your_account_is_not_one_of_them() {
        let all = Settings {
            password_min_length: Some(15),
            smtp_host: Some(String::new()),
            keep_camera_data: Some(false),
            signin_image_side: Some("right".into()),
            ..Settings::default()
        };
        assert_eq!(
            ids(&all, true),
            ["project", "security", "email", "files", "signin", "system"]
        );
        assert_eq!(ids(&Settings::default(), false), ["project", "system"]);
    }
}
