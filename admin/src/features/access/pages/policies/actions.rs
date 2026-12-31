//! What the policies pages do: make, rename and delete a policy. Each action starts its `_now` part in the background; the tests drive
//! that part against the fake server.

use crate::app::state::AppState;
use crate::features::access::{self, api as access_api};
use crate::util::late::set_if_alive;
use crate::{i18n::t, router::Route};
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, AccessPolicyChange, NewAccessPolicy};

/// Make a policy (`existing` none) or rename `existing`; a refusal is said in the dialog.
pub fn save(
    st: AppState,
    existing: Option<AccessPolicy>,
    name: String,
    description: String,
    open: Signal<bool>,
    error: Signal<String>,
) {
    dioxus::core::spawn_forever(save_now(st, existing, name, description, open, error));
}

/// What a rename changes: only the values that differ from those the dialog opened with, so a description that somebody else changed
/// meanwhile is not written back (the PATCH keeps what it is not sent, #1180).
pub(super) fn changed(was: &AccessPolicy, name: String, description: String) -> AccessPolicyChange {
    AccessPolicyChange {
        name: (name != was.name).then_some(name),
        description: (description != was.description).then_some(description),
    }
}

pub(super) async fn save_now(
    st: AppState,
    existing: Option<AccessPolicy>,
    name: String,
    description: String,
    open: Signal<bool>,
    error: Signal<String>,
) {
    let created = existing.is_none();
    let made = match existing {
        Some(p) => {
            let change = changed(&p, name, description);
            let r = access_api::change_access_policy(st, &p.id, &change).await;
            r.map(|()| (p.id, t!("access-policies-renamed")))
        }
        None => {
            let body = NewAccessPolicy { name, description };
            let r = access_api::create_access_policy(st, &body).await;
            r.map(|p| (p.id, t!("access-policies-created")))
        }
    };
    match made {
        Ok((id, said)) => {
            // Only a new policy opens its page, and only for a person who has not closed the dialog meanwhile; a rename is on its page.
            let still_open = open.try_peek().map(|o| *o).unwrap_or(false);
            set_if_alive(open, false);
            st.notify(said, false);
            st.bump();
            if created && still_open {
                st.navigate(Route::Access(access::Route::Policies(Some(id))));
            }
        }
        Err(e) => {
            set_if_alive(error, e);
        }
    }
}

/// Delete a policy, then leave its page. The server refuses (409) a policy that a role still holds; the refusal is shown as the server worded it, and the page stays.
pub fn delete_policy(st: AppState, id: String, confirm: Signal<bool>) {
    spawn(delete_policy_now(st, id, confirm));
}

pub(super) async fn delete_policy_now(st: AppState, id: String, mut confirm: Signal<bool>) {
    confirm.set(false);
    match access_api::remove_access_policy(st, &id).await {
        Ok(()) => {
            st.notify(t!("access-policies-deleted"), false);
            st.bump();
            st.reload_abilities_soon();
            st.navigate(Route::Access(access::Route::Policies(None)));
        }
        Err(e) => st.notify(e, true),
    }
}
