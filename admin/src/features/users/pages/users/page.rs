//! One user as a full page (`/admin/users/{id}`, or `/admin/users/new`):
//! Profile, Roles, Sessions and Activity tabs, with breadcrumbs and one Save button. A new person is one form: profile and roles together.

use super::draft::use_follow_stored;
use super::form::ProfileFields;
use super::limited::drawn;
use super::refusal::{hint_of, Field, RefusalAlert, Said};
use super::role_picker::RolesPart;
use super::role_rights::Account;
use super::rows::{display_name, draft_of};
use super::sessions::SessionsTab;
use super::start::{fresh, Start};
use super::unread_roles::{last_read, PersonWithoutRoles, UnreadRoles};
use super::{actions, head, read_only_why, UserDraft};
use crate::app::state::{AppState, Reads, Rights, Writes};
use crate::components::use_announce_refusals;
use crate::components::Loader;
use crate::components::{Breadcrumbs, Confirm, Crumb, ErrorAlert, PageHead, ReadOnlyNotice, Tabs};
use crate::features::access::api as access_api;
use crate::features::activity::api as activity_api;
use crate::features::activity::ActivityList;
use crate::features::users;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::router::Route;
use activity_api::Filter;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;

/// The system resource of users: what the page needs and what its controls ask about.
pub(super) const USERS: &str = "headla:users";

#[component]
pub fn UserPage(id: Option<String>) -> Element {
    let st = use_context::<AppState>();
    let wanted = id.clone();
    // The roles as they were read last: a form that is open goes on with them when a later read fails (issue #1802).
    let mut held = use_signal(|| None::<Vec<Role>>);
    let mut data = use_resource(move || {
        let wanted = wanted.clone();
        async move {
            let _ = (st.version)();
            let user = match &wanted {
                Some(id) => Some(users_api::one(st, id).await?),
                None => None,
            };
            let (roles, said) = last_read(held.peek().clone(), access_api::needed_roles(st).await);
            held.set(roles.clone());
            Ok::<_, String>((user, roles, said))
        }
    });
    let again = move |()| data.restart();
    let (user, roles, said) = match &*data.read() {
        None => return rsx! { Loader {} },
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((u, None, said))) => {
            return rsx! { PersonWithoutRoles { user: u.clone(), said: said.clone().unwrap_or_default(), again } }
        }
        Some(Ok((u, Some(r), said))) => (u.clone(), r.clone(), said.clone()),
    };
    rsx! { UserForm { key: "{id:?}", user, roles, unread: said, again } }
}

/// Whether the form is locked and whether the page says it is read-only. A new person needs `insert`, one who exists `update`: without
/// it the form is read-only, also at /admin/users/new (#546 review). A person who may still delete is not told the page is read-only,
/// but on the page of an administrator (`closed`, see `Account::closed`) Delete is not offered, so they are told too (issue #1204).
fn lock(rights: Rights, editing: bool, closed: bool) -> (bool, bool) {
    let locked = !rights.saves(editing, false);
    (locked, locked && (closed || !(editing && rights.delete)))
}

#[component]
fn UserForm(
    user: Option<User>,
    roles: Vec<Role>,
    /// Why the roles could not be read again: `roles` are then the ones read last.
    unread: Option<String>,
    again: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let rights = Rights::of(&st, USERS);
    let editing = user.is_some();
    // The account of an administrator is read by one who is not one: names only (issue #1113); a role can close a part (issue #1193).
    let account = Account::of(&st, user.as_ref(), &roles);
    // A grant limited to some fields (issue #1249): boxes outside the list are locked, what needs the whole grant is not offered, and a
    // list that nobody can be added with leaves only the reason in place of the form of a new person (issue #1480).
    let changes = Rights::changes(&st, USERS);
    let uid = user.as_ref().map(|u| u.id.clone());
    let own = st.me.read().as_ref().map(|m| m.user.id.clone()) == uid;
    let writes = match (editing, own) {
        (false, _) => Rights::adds(&st, USERS),
        (true, true) => changes.clone().own(),
        (true, false) => changes.clone(),
    };
    let (locked, notice) = lock(rights, editing, account.closed());
    let refusal = if editing {
        None
    } else {
        Start::offered(&st).refusal()
    };
    let locked = locked || refusal.is_some();
    let initial = user
        .as_ref()
        .map(draft_of)
        .unwrap_or_else(|| fresh(super::form::mail_ready(st)));
    let draft = use_signal(move || Some(initial));
    use_follow_stored(draft, user.clone());
    let error = use_signal(|| None::<Said>);
    // Said from the server reply, once per refusal: the fields under the form are silenced (issue #755).
    use_announce_refusals(move || hint_of(&error.read()));
    let tab = use_signal(|| "profile".to_string());
    // The row picked on the Activity tab is shown in the panel; another tab has no such row (issue #512).
    use_effect(move || {
        let _ = tab();
        let mut active = st.active;
        active.set(None);
    });
    let confirm = use_signal(|| None::<String>);
    // A person's own page shows all of them, whatever the grant to read people says (issue #1142).
    let reads = Reads::of(&st, USERS);
    let zoned = |u: &&User| own || u.time_zone.is_some() || reads.field("time_zone");
    let zone = user.as_ref().filter(zoned).map(|u| u.time_zone.clone());
    let sees_all = own || reads.whole();
    // Without the right to read roles nothing of them is here, as nobody could name them (issue #1759).
    let named = access_api::named(&st);
    let keys = head::tab_keys(
        named && user.as_ref().is_none_or(|u| u.roles.is_some()),
        sees_all,
        Rights::reads(&st, "headla:activity"),
    );
    rsx! {
        UserHead { user: user.clone(), draft, error, confirm, rights: rights.whole_change(&changes), locked, account: account.clone() }
        if let Some(said) = unread {
            UnreadRoles { said, means: t!("users-roles-unread-open"), again }
        }
        if let Some(why) = refusal {
            ReadOnlyNotice { title: t!("users-users-cannot-add"), text: why }
        } else if notice {
            // A person's page names that person; a new-user form has no person yet (review of #555).
            ReadOnlyNotice { title: if editing { t!("users-user-read-only") } else { t!("users-users-read-only") }, text: read_only_why(sees_all && named) }
        }
        if let Some(said) = error() {
            RefusalAlert { said, tab }
        }
        if drawn(editing, !locked) {
            UserBody { draft, roles, keys, uid, zone, locked, account: account.clone(), writes, manage: account.signs_out(own, locked, changes.whole()), tab, marked: error().and_then(|e| e.field) }
        }
    }
}

/// The way back, the name of the person and the header with Cancel and Save (for a person who may save: not `locked`) and the menu;
/// the confirmation of a delete.
#[component]
fn UserHead(
    user: Option<User>,
    draft: Signal<Option<UserDraft>>,
    error: Signal<Option<Said>>,
    confirm: Signal<Option<String>>,
    rights: Rights,
    locked: bool,
    account: Account,
) -> Element {
    let st = use_context::<AppState>();
    let mut confirm = confirm;
    let editing = user.is_some();
    let name = user
        .as_ref()
        .map(display_name)
        .unwrap_or_else(|| t!("common-new-user"));
    let email = user
        .as_ref()
        .map(|u| u.address().to_string())
        .unwrap_or_default();
    let more = head::menu(st, rights, (user.as_ref(), &account), confirm);
    rsx! {
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("common-users"), Route::Users(users::Route::List)), Crumb::here(&name)] }
        // One header for every form page (issue #341): a bar that stays at the top, with the state of the form beside the title.
        PageHead { icon: "user-cog", title: name.clone(), subtitle: if editing { email } else { t!("users-users-new-about") }, more,
            bar: t!("users-users-actions"), status: if editing || locked { String::new() } else { t!("users-users-state-new") },
            if !locked {
                button { class: "btn btn-default", r#type: "button", onclick: move |_| st.navigate(Route::Users(users::Route::List)), {t!("common-cancel")} }
                button { class: "btn btn-filled", r#type: "button", "data-testid": "user-save", onclick: move |_| actions::save(st, draft, error), {t!("common-save")} }
            }
        }
        if confirm().is_some() {
            Confirm { title: t!("users-users-remove-this-user"), text: t!("common-they-will-no-longer-be"), confirm_label: t!("users-users-remove-user"),
                on_confirm: move |_| actions::remove(st, confirm), on_close: move |_| confirm.set(None) }
        }
    }
}

/// The tabs and the card under them of a person who exists (`uid`); a new person is one form, profile and roles together.
#[component]
fn UserBody(
    draft: Signal<Option<UserDraft>>,
    roles: Vec<Role>,
    /// The keys of the tabs (`head::tab_keys`); of a new person, whether the form has the roles.
    keys: Vec<&'static str>,
    uid: Option<String>,
    /// The zone the person chose (issue #109), for one who exists: `Some(None)` when they chose none.
    zone: Option<Option<String>>,
    locked: bool,
    account: Account,
    /// The fields the viewer may write (issue #1249), and whether they may sign devices out (`Account::signs_out`).
    writes: Writes,
    manage: bool,
    tab: Signal<String>,
    /// The field a refused save names (issue #508).
    marked: Option<Field>,
) -> Element {
    if uid.is_none() {
        return rsx! {
            div { class: "card form-card", style: "margin-top:1rem", "data-testid": "user-tab-profile",
                fieldset { class: "read-only-form stack", disabled: locked,
                    ProfileFields { draft, locked, writes: writes.clone() }
                    if keys.contains(&"roles") && writes.field("roles") {
                        RolesPart { draft, roles, locked, writes }
                    }
                }
            }
        };
    }
    rsx! {
        Tabs { tabs: head::tabs(keys), active: tab }
        TabBody { tab: tab(), draft, roles, uid, zone, locked, account, writes, manage, marked }
    }
}

/// The card under the tabs.
#[component]
fn TabBody(
    tab: String,
    draft: Signal<Option<UserDraft>>,
    roles: Vec<Role>,
    uid: Option<String>,
    /// The zone the person chose (issue #109).
    zone: Option<Option<String>>,
    locked: bool,
    account: Account,
    writes: Writes,
    manage: bool,
    /// The field a refused save names (issue #508).
    marked: Option<Field>,
) -> Element {
    let form = tab == "profile" || tab == "roles";
    rsx! {
        div { class: if form { "card form-card" } else { "card" }, style: "margin-top:1rem", "data-testid": "user-tab-{tab}",
            // A person who may only read users reads the form with every field disabled (issue #546); the tabs above stay usable.
            fieldset { class: "read-only-form", disabled: form && locked,
                match tab.as_str() {
                    "roles" => rsx! { RolesPart { draft, roles, locked, writes, refused: marked == Some(Field::Roles) } },
                    "sessions" => rsx! { SessionsTab { user: uid.clone(), manage, missing: account.missing_role().map(String::from) } },
                    "activity" => rsx! { ActivityTab { user: uid.unwrap_or_default() } },
                    _ => rsx! { ProfileFields { draft, locked, account, zone, writes, refused: marked == Some(Field::Status) } },
                }
            }
        }
    }
}

/// What this person changed.
#[component]
fn ActivityTab(user: String) -> Element {
    rsx! {
        div { style: "margin:-1.25rem", "data-testid": "user-activity",
            ActivityList {
                pinned: Filter { user, ..Default::default() },
                filters: false,
                list: "user-activity",
                empty: t!("users-users-this-person-has-not-changed"),
            }
        }
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
