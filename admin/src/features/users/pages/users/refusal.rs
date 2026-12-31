//! What the page of a person says when a save is refused (issue #508). The server keeps at least one active administrator and
//! refuses the change that would leave none as a conflict that names its field (`status` or `roles`); only that refusal gets its
//! own words: the alert names the refused action as its title, says what to set back, and offers a button that brings the marked
//! field into view, whose short hint points back at the alert. The alert has no role of its own: the hint is said once in the assertive region (issue #755). Any other refusal keeps the general title and the server's message.

use super::rows::display_name;
use super::UserDraft;
use crate::api::Refused;
use crate::components::{icons, Alert};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::users::User;

/// The field that caused a refusal, marked on the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Status,
    Roles,
}

impl Field {
    /// The tab the field is on, and the test id of its box.
    fn place(self) -> (&'static str, &'static str) {
        match self {
            Field::Status => ("profile", "user-status"),
            Field::Roles => ("roles", "user-roles"),
        }
    }
}

/// What the alert over the form says, and the field it marks.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub title: String,
    pub text: String,
    pub field: Option<Field>,
}

impl Said {
    /// A refusal the page has nothing more to say about: the general title and the server's message.
    pub fn general(text: String) -> Said {
        Said {
            title: t!("components-alert-something-went-wrong"),
            text,
            field: None,
        }
    }
}

/// The short hint under the marked field, which is what a screen reader is told: the alert already carries the long text.
pub fn hint_of(said: &Option<Said>) -> String {
    match said.as_ref().and_then(|s| s.field) {
        Some(Field::Status) => t!("users-last-admin-status-field"),
        Some(Field::Roles) => t!("users-last-admin-role-field"),
        None => String::new(),
    }
}

/// The field a refusal of the last administrator names, if `r` is one.
fn named_field(r: &Refused) -> Option<Field> {
    if r.code != "STATE_CONFLICT" {
        return None;
    }
    r.fields.iter().find_map(|f| match f.field.as_str() {
        "status" => Some(Field::Status),
        "roles" => Some(Field::Roles),
        _ => None,
    })
}

/// The title that names the refused action.
fn title_of(field: Field, status: &str) -> String {
    match (field, status) {
        (Field::Roles, _) => t!("users-last-admin-role-title"),
        (Field::Status, "suspended") => t!("users-last-admin-suspend-title"),
        (Field::Status, "archived") => t!("users-last-admin-archive-title"),
        (Field::Status, _) => t!("users-last-admin-status-title"),
    }
}

/// What the page says about the refusal `r` of saving `draft` over the person as stored, `before`.
pub fn said_of(r: &Refused, before: Option<&User>, draft: &UserDraft) -> Said {
    let (Some(field), Some(before)) = (named_field(r), before) else {
        return Said::general(r.message.clone());
    };
    let name = display_name(before);
    let text = match field {
        Field::Status => t!("users-last-admin-status-text", name = isolate(&name)),
        Field::Roles => t!("users-last-admin-role-text", name = isolate(&name)),
    };
    Said {
        title: title_of(field, &draft.status),
        text,
        field: Some(field),
    }
}

/// The alert of a refused save; for the last administrator, with a button that opens the tab of the marked field and moves
/// the focus to it once that tab is drawn (on a phone the field is often out of view).
#[component]
pub fn RefusalAlert(said: Said, tab: Signal<String>) -> Element {
    let mut tab = tab;
    let mut go = use_signal(|| false);
    let place = said.field.map(Field::place);
    use_effect(move || {
        if let (true, Some((_, testid))) = (go(), place) {
            go.set(false);
            crate::platform::invalid::focus(testid);
        }
    });
    rsx! {
        div { style: "margin-bottom:1rem",
            Alert { color: "red", icon: "circle-exclamation-point", title: said.title, testid: "error-alert",
                "{said.text}"
                if let Some((on, _)) = place {
                    div { class: "alert-actions",
                        button { class: "btn btn-default", r#type: "button", "data-testid": "refusal-go",
                            onclick: move |_| {
                                tab.set(on.to_string());
                                go.set(true);
                            },
                            {icons::icon("arrow-right", 16)}
                            if on == "roles" { {t!("users-last-admin-go-roles")} } else { {t!("users-last-admin-go-status")} }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;
