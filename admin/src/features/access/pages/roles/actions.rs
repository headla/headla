//! What the roles page does: role changes, the levels of the Access table, members (the side panel's save is in `save.rs`). Each action
//! starts its `_now` part in the background; the tests drive that part against the fake server.

use super::details::{base_problem, key_problem, settled, settled_base, Details};
use super::preset;
use super::turns::{held_policies, in_turn, CellKey};
use crate::api::Refused;
use crate::app::state::AppState;
use crate::features::access;
use crate::features::access::api as access_api;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::{GrantBody, Role};

/// A grant with every column.
fn grant(cell: &CellKey, effect: &str) -> GrantBody {
    GrantBody {
        role: cell.role.clone(),
        collection: cell.collection.clone(),
        privilege: cell.privilege.clone(),
        effect: effect.into(),
        columns: None,
        presets: None,
    }
}

/// The one success path of the page: reload the data and read the abilities again (the change may be the person's own), or show
/// the error.
fn reload_or_say(st: AppState, r: Result<(), String>) {
    let mut steps = Steps::default();
    let r = steps.note(r);
    steps.end(st, r);
}

/// A change sent as several requests. Once one of them went through, access has changed, even when a later one is refused.
#[derive(Default)]
pub(super) struct Steps {
    changed: bool,
}

impl Steps {
    /// Count one request's answer and hand it back.
    pub(super) fn note(&mut self, r: Result<(), String>) -> Result<(), String> {
        self.changed |= r.is_ok();
        r
    }

    /// Reload the data and read the abilities again when anything changed.
    pub(super) fn reload(&self, st: AppState) {
        if self.changed {
            st.bump();
            st.reload_abilities_soon();
        }
    }

    /// End the change: reload when any request went through, and show the refusal that stopped it.
    fn end(self, st: AppState, r: Result<(), String>) {
        self.reload(st);
        if let Err(e) = r {
            st.notify(e, true);
        }
    }
}

/// Require two-factor sign-in for a role (refused for a role you hold before you set it up).
pub fn set_two_factor(st: AppState, id: String, on: bool) {
    spawn(set_two_factor_now(st, id, on));
}

async fn set_two_factor_now(st: AppState, id: String, on: bool) {
    reload_or_say(st, access_api::set_two_factor(st, &id, on).await);
}

/// Attach the access policy `policy` to the role `role` (`on`), or detach it (issue #1369); the page reloads, a refusal is shown.
pub fn attach(st: AppState, role: String, policy: String, on: bool) {
    spawn(attach_now(st, role, policy, on));
}

async fn attach_now(st: AppState, role: String, policy: String, on: bool) {
    reload_or_say(st, access_api::attach(st, &role, &policy, on).await);
}

/// Rename a role: save the name, the description and the key of the Details tab. A refused key is said at its box (issue #419);
/// any other refusal is a message. `saving` is on while the request runs (Save is off then); what is typed meanwhile stays.
pub fn rename(st: AppState, role: Role, draft: Signal<Option<Details>>, mut saving: Signal<bool>) {
    if saving() {
        return;
    }
    saving.set(true);
    spawn(rename_now(st, role, draft, saving));
}

async fn rename_now(
    st: AppState,
    role: Role,
    mut draft: Signal<Option<Details>>,
    mut saving: Signal<bool>,
) {
    let sent = Details::of(&role, &draft());
    let change = sent.change(&role);
    let r = access_api::change(st, &role.id, &change).await;
    saving.set(false);
    match r {
        Ok(()) => {
            draft.set(settled(draft(), &sent, String::new()));
            st.notify(t!("access-details-saved"), false);
            st.bump();
            // Another base is another access, maybe the person's own (issue #1471).
            if change.based_on.is_some() {
                st.reload_abilities_soon();
            }
        }
        Err(r) => refused(st, r, &sent, draft),
    }
}

/// A refused save: the key's and the base's messages stand under their boxes; any other refusal is a message.
fn refused(st: AppState, r: Refused, sent: &Details, mut draft: Signal<Option<Details>>) {
    let (key, base) = (key_problem(&r), base_problem(&r));
    if key.is_none() && base.is_none() {
        return st.notify(r.message, true);
    }
    if let Some(said) = key {
        draft.set(settled(draft(), sent, said));
    }
    if let Some(said) = base {
        draft.set(settled_base(draft(), sent, said));
    }
}

/// Delete a role, read the abilities again (it may have been the person's own), then leave its page.
pub fn delete_role(st: AppState, id: String, confirm: Signal<bool>) {
    spawn(delete_role_now(st, id, confirm));
}

async fn delete_role_now(st: AppState, id: String, mut confirm: Signal<bool>) {
    confirm.set(false);
    let r = access_api::remove(st, &id).await;
    let done = r.is_ok();
    if done {
        st.notify(t!("access-roles-role-deleted"), false);
    }
    reload_or_say(st, r);
    if done {
        st.navigate(Route::Access(access::Route::Roles(None)));
    }
}

/// Take away the row policies the cell has now, one request after the other.
async fn remove_policies(st: AppState, cell: &CellKey, steps: &mut Steps) -> Result<(), String> {
    for id in held_policies(st, cell).await? {
        steps.note(access_api::delete_policy(st, id).await)?;
    }
    Ok(())
}

/// "No": the grant and the row policies of the cell are gone. The task belongs to no component: the side panel closes as it asks for
/// this, and a task of the panel would end with it before the grant is taken away (issue #1350).
pub fn choose_no(st: AppState, cell: CellKey) {
    dioxus::core::spawn_forever(choose_no_now(st, cell));
}

pub(super) async fn choose_no_now(st: AppState, cell: CellKey) {
    in_turn(&cell, async {
        let mut steps = Steps::default();
        let r = async {
            let (role, coll, privilege) = (&cell.role, &cell.collection, &cell.privilege);
            steps.note(access_api::clear_grant(st, role, coll, privilege).await)?;
            remove_policies(st, &cell, &mut steps).await
        }
        .await;
        steps.end(st, r);
    })
    .await;
}

/// "All": every item, every field and anything may be saved. Sent to the end even when the page is left, like [`choose_no`].
pub fn choose_all(st: AppState, cell: CellKey) {
    dioxus::core::spawn_forever(choose_all_now(st, cell));
}

async fn choose_all_now(st: AppState, cell: CellKey) {
    in_turn(&cell, async {
        let mut steps = Steps::default();
        let r = async {
            let mut all = grant(&cell, "allow");
            // The server keeps the presets of the grant it replaces when none are named: All says there are none.
            all.presets = preset::asks_fill_in(&cell.privilege, &cell.collection).then_some(None);
            steps.note(access_api::set_grant(st, &all).await)?;
            remove_policies(st, &cell, &mut steps).await
        }
        .await;
        steps.end(st, r);
    })
    .await;
}

/// "Blocked": a deny, which wins over an allow from another role. It may wait for its turn, so it too is sent when the page is left.
pub fn choose_blocked(st: AppState, cell: CellKey) {
    dioxus::core::spawn_forever(choose_blocked_now(st, cell));
}

async fn choose_blocked_now(st: AppState, cell: CellKey) {
    in_turn(&cell, async {
        reload_or_say(st, access_api::set_grant(st, &grant(&cell, "deny")).await);
    })
    .await;
}

/// Give or take a role: `roles` is the user's new list.
pub fn set_member_roles(st: AppState, user: String, roles: Vec<String>, added: bool) {
    spawn(set_member_roles_now(st, user, roles, added));
}

async fn set_member_roles_now(st: AppState, user: String, roles: Vec<String>, added: bool) {
    let r = users_api::set_roles(st, &user, roles).await.map(|_| ());
    if added && r.is_ok() {
        st.notify(t!("access-roles-member-added"), false);
    }
    reload_or_say(st, r);
}

#[cfg(test)]
#[path = "actions_all_tests.rs"]
mod all_tests;
#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
