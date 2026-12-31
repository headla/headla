//! Users: the list, and each person on a page of their own (profile, roles,
//! sessions, activity).

mod actions;
mod draft;
mod form;
mod head;
mod invite_summary;
mod limited;
mod list;
mod page;
mod refusal;
mod role_picker;
mod role_rights;
mod rows;
mod sessions;
mod start;
mod unread_roles;

pub use draft::UserDraft;
pub use page::UserPage;

use crate::app::state::{AppState, Reads, Rights};
use crate::components::data_table::use_table;
use crate::components::{Action, ErrorAlert, PageHead, ReadOnlyNotice};
use crate::features::access::api as access_api;
use crate::features::users;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;
use list::UsersList;
use start::Start;
use unread_roles::{listed, UnreadRoles};

/// Why the page is read-only: a role that reads only some fields of people (`whole` is false) does not show everything (issue #1142).
fn read_only_why(whole: bool) -> String {
    if whole {
        t!("common-read-only-why")
    } else {
        t!("users-users-read-only-some")
    }
}

/// What the list shows of people: what the person may read of them, without the roles when they may not read roles (issue #1759).
fn shown(st: &AppState) -> Reads {
    let reads = Reads::of(st, page::USERS);
    if access_api::named(st) {
        reads
    } else {
        reads.without("roles")
    }
}

#[component]
pub fn UsersPage() -> Element {
    let st = use_context::<AppState>();
    let phone = crate::app::state::prefs::window_width() <= 600;
    let reads = shown(&st);
    let table = use_table(
        if phone { "users.phone" } else { "users" },
        &rows::columns(phone, &reads),
        25,
    );
    let mut data = use_resource(move || async move {
        let _ = (st.version)();
        let reads = shown(&st);
        let people = users_api::sorted(st, list::server_sort(table.sort_param(), &reads)).await?;
        let roles = access_api::needed_roles(st).await;
        if roles.is_err() {
            // Nobody can be selected then, so nobody ticked before stays selected, with no box to untick them (issue #1802).
            let mut selection = table.selection;
            selection.write().clear();
        }
        Ok::<(Vec<User>, Result<Vec<Role>, String>), String>((people, roles))
    });
    let rights = Rights::of(&st, page::USERS);
    let (users, roles, loading) = match &*data.read() {
        None => (vec![], Ok(vec![]), true),
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((u, r))) => (u.clone(), r.clone(), false),
    };
    let unread = roles.as_ref().err().cloned();
    let (reads, deletes) = listed(reads, rights.delete, unread.is_some());
    let columns = rows::columns(phone, &reads);
    rsx! {
        PageHead { icon: "user-cog",
            title: t!("common-users"),
            subtitle: t!("users-users-people-who-can-sign-in"),
            action: (rights.create && Start::offered(&st).refusal().is_none()).then(|| Action::new(&t!("users-users-create-user"), "new-user", EventHandler::new(move |_| st.navigate(Route::Users(users::Route::New)))).labelled()),
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("users-users-read-only"), text: read_only_why(shown(&st).whole()) }
        }
        if let Some(said) = unread {
            UnreadRoles { said, means: t!("users-roles-unread-list"), again: move |()| data.restart() }
        }
        UsersList { table, columns, users, roles: roles.unwrap_or_default(), reads, loading, deletes }
    }
}
