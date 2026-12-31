//! The fields of a user's profile; the roles are in `role_picker.rs`.

use super::limited::{drawn, example, LimitedNote};
use super::role_rights::Account;
use super::start::Start;
use super::UserDraft;
use crate::app::state::{project_zone, AppState, Writes};
use crate::components::{
    title_case_options, Checkbox, LockableButton, RequiredNote, SelectField, TextField,
};
use crate::i18n::{isolate, t, zone};
use dioxus::prelude::*;

/// Change one field of the draft.
pub fn edit(mut draft: Signal<Option<UserDraft>>, f: impl FnOnce(&mut UserDraft)) {
    if let Some(x) = draft.write().as_mut() {
        f(x);
    }
}

/// Whether the server can send email (so users can be invited instead of given a password).
pub fn mail_ready(st: AppState) -> bool {
    st.me.read().as_ref().is_some_and(|m| m.mail_ready)
}

/// The zone a person's times are shown in, in words: their own with its offset, else the project's default, else their browser's.
fn zone_text(own: Option<&str>, project: Option<&str>) -> String {
    match (own, project) {
        (Some(z), _) => zone::label(z),
        (None, Some(p)) => t!(
            "users-users-time-zone-project",
            zone = isolate(&zone::label(p))
        ),
        (None, None) => t!("users-users-time-zone-browser"),
    }
}

/// Why each part of what a person signs in with is closed; empty and none when it is open.
#[derive(Default)]
struct Closed {
    address: String,
    password: String,
    invite: Option<String>,
}

impl Closed {
    /// For one who has no right to the role `role` of the person (issue #1193).
    fn by(role: &str) -> Closed {
        let role = isolate(role);
        let area = &t!("common-roles-permissions");
        Closed {
            address: t!("users-sign-in-needs-address", role = role, area = area),
            password: t!("users-sign-in-needs-password", role = role, area = area),
            invite: Some(t!("users-sign-in-needs-invite", role = role, area = area)),
        }
    }
}

/// Email, name, password and status. `locked`: the person may only read users (issue #546), so nothing is marked required and there is no
/// password to type.
#[component]
pub fn ProfileFields(
    draft: Signal<Option<UserDraft>>,
    /// The person may only read users: no required marks and no password box (issue #546).
    #[props(default)]
    locked: bool,
    /// What the viewer may change: an administrator's account is read only but for the names, with a note (issue #1113); a role the viewer
    /// has no right to keeps the email address and the password, with the reason (issue #1193). A `locked` form gets no note: the
    /// read-only notice of the page says why.
    #[props(default)]
    account: Account,
    /// The status is what a refused save names: the last active administrator (issue #508). The hint under it only points back at
    /// the alert, which says why.
    #[props(default)]
    refused: bool,
    /// The zone the person chose, for one who exists (issue #109): `Some(None)` when they chose none.
    #[props(default)]
    zone: Option<Option<String>>,
    /// The fields the viewer may write (issue #1249): a box outside the list is locked, with one note.
    #[props(default)]
    writes: Writes,
) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let editing = d.id.is_some();
    let shut = |field: &str| !writes.field(field);
    let hint = |field: &str, text: String| example(!locked && !shut(field), text);
    let has = |field: &str| !d.hides(field) && drawn(editing, !shut(field));
    let closed = account.closed();
    let missing = account.missing_role();
    let sign_in_closed = closed || missing.is_some();
    let why = missing.map(Closed::by).unwrap_or_default();
    let asks_email = !locked && !sign_in_closed && !shut("email");
    let statuses = title_case_options(&["active", "suspended", "archived"]);
    rsx! {
        div { class: "stack",
            // A new password is never required, so with the address closed or hidden no field has the star.
            if asks_email && !d.hides("email") { RequiredNote {} }
            if !locked && !writes.whole() { LimitedNote { adds: !editing } }
            if closed && !locked {
                div { class: "description", "data-testid": "administrator-account-note", {t!("users-users-administrator-account-note")} }
            }
            // The notice over a read-only form says it already.
            if !locked && !d.hidden.is_empty() {
                div { class: "description", "data-testid": "user-fields-hidden", {t!("users-user-fields-hidden")} }
            }
            if !d.hides("email") {
            TextField { label: t!("common-email"), value: d.email.clone(), kind: "email", required: asks_email, disabled: sign_in_closed || shut("email"), reason: why.address, placeholder: hint("email", t!("users-users-email-placeholder")), testid: "user-email", oninput: move |v| edit(draft, |x| x.email = v) }
            }
            if has("first_name") || has("last_name") { div { class: "grid-2",
                if has("first_name") {
                TextField { label: t!("users-users-first-name"), value: d.first.clone(), placeholder: hint("first_name", t!("users-users-first-name-placeholder")), disabled: shut("first_name"), testid: "user-first-name", oninput: move |v| edit(draft, |x| x.first = v) }
                }
                if has("last_name") {
                TextField { label: t!("users-users-last-name"), value: d.last.clone(), placeholder: hint("last_name", t!("users-users-last-name-placeholder")), disabled: shut("last_name"), testid: "user-last-name", oninput: move |v| edit(draft, |x| x.last = v) }
                }
            } }
            FirstSignIn { draft, locked, account, writes: writes.clone() }
            if editing && d.status != "invited" && !d.hides("status") {
                SelectField { label: t!("common-status"), value: d.status.clone(), options: statuses, disabled: closed || shut("status"), testid: "user-status", onchange: move |v| edit(draft, |x| x.status = v),
                    error: if refused { t!("users-last-admin-status-field") } else { String::new() } }
            }
            if let Some(own) = zone {
                // Each person chooses their own zone on their account page; others read it here, as a value like the fields above it
                // (reviews of issue #109).
                TextField { label: t!("users-users-time-zone"), value: zone_text(own.as_deref(), project_zone().as_deref()), disabled: true,
                    testid: "user-time-zone", oninput: move |_| {} }
            }
        }
    }
}

/// What the form says of how the person gets to sign in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WayIn {
    /// A new person who gets an invite.
    Invite,
    /// Invited and not here yet: they choose the password themselves.
    Waiting,
    /// Their status may not be read, so nobody knows whether they still have an invite to accept: no password box (issue #1356).
    Unknown,
    /// A password to type.
    Password,
    /// Nothing, for one who may only read people.
    Nothing,
}

impl WayIn {
    fn of(d: &UserDraft, locked: bool) -> WayIn {
        if d.invite && d.id.is_none() {
            WayIn::Invite
        } else if d.status == "invited" {
            WayIn::Waiting
        } else if locked {
            WayIn::Nothing
        } else if d.hides("status") {
            WayIn::Unknown
        } else {
            WayIn::Password
        }
    }
}

/// Does the menu of the page have "send the invite again"? Not for a limited grant: it needs the whole one (`head::menu_entries`).
fn menu_resends(account: &Account, locked: bool, writes: &Writes) -> bool {
    account.resends_invite(locked || !writes.whole())
}

/// The reason beside the closed "send the invite again"; none when the button is left out. Sending it needs the whole grant, so to a limited one
/// the role that `why` names would not be enough, and no button is drawn (issue #1480).
fn closed_invite(why: Option<String>, writes: &Writes) -> Option<String> {
    why.filter(|_| writes.whole())
}

/// How the person gets to sign in: the invite of a new person, sending it again, or the password.
#[component]
fn FirstSignIn(
    draft: Signal<Option<UserDraft>>,
    locked: bool,
    account: Account,
    writes: Writes,
) -> Element {
    let mail_ready = mail_ready(use_context::<AppState>());
    let Some(d) = draft() else { return rsx! {} };
    let editing = d.id.is_some();
    let missing = account.missing_role();
    let sign_in_closed = account.closed() || missing.is_some();
    let why = missing.map(Closed::by).unwrap_or_default();
    let way = WayIn::of(&d, locked);
    let kept = Start::of(&writes, mail_ready).keeps_invite(d.invite);
    rsx! {
        if !editing && mail_ready {
            Checkbox {
                label: t!("users-users-send-invite-by-email"),
                checked: d.invite,
                testid: "user-invite",
                disabled: kept,
                describedby: if kept { "invite-note" } else { "" },
                onchange: move |on: bool| edit(draft, |x| x.invite = on),
            }
        }
        if way == WayIn::Invite {
            // Close under the words of its box, at their left edge (issue #341).
            div { class: "description cb-note", id: "invite-note", "data-testid": "invite-note",
                {t!("users-users-they-get-email-with-link")}
                if kept { " " {t!("users-users-new-always-invited")} }
            }
        } else if way == WayIn::Waiting {
            div { class: "action-note",
                div { class: "description", "data-testid": "invited-note",
                    // The menu is named only to who can send the invite again from it (issue #1193).
                    if menu_resends(&account, locked, &writes) { {t!("users-users-invited-waiting-for-them-to")} } else { {t!("users-users-invited-waiting")} }
                }
                if let Some(why) = closed_invite(why.invite, &writes) {
                    LockableButton { label: t!("users-users-send-invite-again"), testid: "resend-invite", why, onclick: move |()| {} }
                }
            }
        } else if way == WayIn::Unknown {
            div { class: "description", "data-testid": "status-hidden-note", {t!("users-users-status-hidden")} }
        } else if way == WayIn::Password {
            TextField {
                label: if editing { t!("common-new-password") } else { t!("common-password") }, value: d.password.clone(), kind: "password", required: !editing, disabled: sign_in_closed || !writes.password(), reason: why.password,
                placeholder: if sign_in_closed { t!("users-password-closed") } else { String::new() },
                description: if sign_in_closed { String::new() } else if editing { t!("users-users-leave-empty-to-keep-current") } else { t!("users-users-at-least-12-characters-and") },
                testid: "user-password", oninput: move |v| edit(draft, |x| x.password = v)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // New: no test of this file exists; the closest, `the_first_choice_names_the_zone_it_stands_for` in the account's
    // `time_zone.rs`, names the choices of the person's own select, not what another person's profile reads.
    use super::*;

    #[test]
    fn a_profile_reads_the_own_zone_else_the_project_default_else_the_browser() {
        // Outside a browser every zone reads as UTC; in the browser "Yangon (UTC+06:30)" (step `time-zones`). The zone in use is
        // always named with where it comes from.
        assert_eq!(
            zone_text(Some("Asia/Yangon"), Some("Europe/Berlin")),
            "Yangon (UTC)"
        );
        assert_eq!(
            zone_text(None, Some("Europe/Berlin")),
            "Berlin (UTC), project default"
        );
        assert_eq!(
            zone_text(None, None),
            "Their browser's zone",
            "short enough for the read-only box of a phone (review 3 of issue #109)"
        );
    }

    // Closest test: `a_user_becomes_an_edit_draft` in `rows_tests.rs`, which makes the draft; this reads what the form offers for one.
    #[test]
    fn a_password_is_offered_only_for_a_person_known_to_have_accepted() {
        let person = |status: &str, hidden: Vec<&'static str>| UserDraft {
            id: Some("u1".into()),
            status: status.into(),
            hidden,
            ..UserDraft::default()
        };
        let way = |d: &UserDraft| (WayIn::of(d, false), WayIn::of(d, true));
        let active = person("active", vec!["email"]);
        assert_eq!(way(&active), (WayIn::Password, WayIn::Nothing));
        let invited = person("invited", vec![]);
        assert_eq!(way(&invited), (WayIn::Waiting, WayIn::Waiting));
        // A hidden status is unknown, not active: the person may still have an invite to accept (issue #1356).
        let unknown = person("", vec!["status"]);
        assert_eq!(way(&unknown), (WayIn::Unknown, WayIn::Nothing));
        let new = |invite: bool| UserDraft {
            invite,
            ..UserDraft::default()
        };
        assert_eq!(WayIn::of(&new(true), false), WayIn::Invite);
        assert_eq!(WayIn::of(&new(false), false), WayIn::Password);
        // Only a new person is invited from the form.
        let stored = UserDraft {
            invite: true,
            ..active
        };
        assert_eq!(WayIn::of(&stored, false), WayIn::Password);
    }

    // Closest test: the one above, which reads the way in; this reads the note under it, which names the menu only when it has the entry.
    #[test]
    fn the_invite_note_names_the_menu_only_for_the_whole_grant() {
        let open = Account::Open;
        assert!(menu_resends(&open, false, &Writes::default()));
        assert!(!menu_resends(&open, false, &Writes::only(&["status"])));
        assert!(!menu_resends(&open, true, &Writes::default()));
        // The closed button that names the missing role is there only when that role is all that is missing (issue #1480).
        let why = Closed::by("Editor").invite;
        assert!(why.is_some());
        assert_eq!(closed_invite(why.clone(), &Writes::default()), why);
        assert_eq!(closed_invite(why, &Writes::only(&["status"])), None);
        assert_eq!(closed_invite(None, &Writes::default()), None);
    }
}
