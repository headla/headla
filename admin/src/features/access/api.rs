//! `/roles`, `/permissions` (grants) and `/policies` (row policies).

use crate::api::enc;
use crate::api::pages::every;
use crate::api::typed::{ask_maybe, bare, read, send, send_only, send_only_refused};
use crate::api::Refused;
use crate::app::state::{AppState, Rights};
use headla_wire::access::{
    AccessPolicy, AccessPolicyChange, Grant, GrantBody, NewAccessPolicy, NewRole, Policy,
    PolicyBody, Role, RoleChange,
};
use headla_wire::access_abilities::Abilities;
use headla_wire::auth::AccessToken;

/// The system resource of roles.
const ROLES: &str = "headla:roles";

pub async fn all(st: AppState) -> Result<Vec<Role>, String> {
    sorted(st, None).await
}

/// May the signed-in person read the roles, so that a page of another subject can name them? One that may not shows nothing of roles
/// (issue #1759).
pub fn named(st: &AppState) -> bool {
    Rights::reads(st, ROLES)
}

/// The roles a page of another subject names or offers. Empty for a person who may not read roles, which are then not asked for
/// ([`Rights::ask`]), and when the read failed.
pub async fn to_name(st: AppState) -> Vec<Role> {
    let roles = Rights::ask(st, ROLES, all(st)).await;
    roles.unwrap_or_default()
}

/// The roles a page needs to tell what the people it shows may do. Empty only for a person who may not read roles, which are then not asked
/// for; when the read of one who may fails, that is the answer: nobody is shown as if they had no role (issue #1802).
pub async fn needed_roles(st: AppState) -> Result<Vec<Role>, String> {
    if !named(&st) {
        return Ok(vec![]);
    }
    all(st).await
}

/// Every role, read page by page, sorted by the API (`name`, `-members`, …); with no sort, the order the admin shows them in: the built-in roles first, each
/// kind by name. The API itself keeps the stored order when no sort is asked for (issue #736).
pub async fn sorted(st: AppState, sort: Option<String>) -> Result<Vec<Role>, String> {
    let path = match sort {
        Some(s) => format!("/roles?sort={}", enc(&s)),
        None => "/roles?sort=kind,name".to_string(),
    };
    let list = every(st, &path, |r: &Role| &r.id).await;
    list.map_err(|r| r.message)
}

/// One role (`GET /roles/{id}`), for a page about that role alone.
pub async fn one(st: AppState, id: &str) -> Result<Role, String> {
    read(st, &format!("/roles/{}", enc(id))).await
}

pub async fn grants(st: AppState) -> Result<Vec<Grant>, String> {
    read(st, "/permissions").await
}

pub async fn policies(st: AppState) -> Result<Vec<Policy>, String> {
    read(st, "/policies").await
}

/// The access policies (`GET /access-policies`): named sets of permissions that a role can use.
pub async fn access_policies(st: AppState) -> Result<Vec<AccessPolicy>, String> {
    read(st, "/access-policies").await
}

/// Attach the access policy `policy` to the role `role`, or detach it; both may be repeated safely (issue #1368).
pub async fn attach(st: AppState, role: &str, policy: &str, on: bool) -> Result<(), String> {
    let path = format!("/roles/{}/access-policies/{}", enc(role), enc(policy));
    bare(st, if on { "PUT" } else { "DELETE" }, &path).await
}

/// The grants of one holder, a role or an access policy (`GET /permissions?role=<id>`).
pub async fn grants_of(st: AppState, holder: &str) -> Result<Vec<Grant>, String> {
    read(st, &format!("/permissions?role={}", enc(holder))).await
}

/// The row policies of one holder (`GET /policies?role=<id>`).
pub async fn policies_of(st: AppState, holder: &str) -> Result<Vec<Policy>, String> {
    read(st, &format!("/policies?role={}", enc(holder))).await
}

/// Create an access policy; returns it.
pub async fn create_access_policy(
    st: AppState,
    body: &NewAccessPolicy,
) -> Result<AccessPolicy, String> {
    send(st, "POST", "/access-policies", body).await
}

/// Change the name or the description of an access policy; a refusal is the server's own words.
pub async fn change_access_policy(
    st: AppState,
    id: &str,
    change: &AccessPolicyChange,
) -> Result<(), String> {
    send_only(
        st,
        "PATCH",
        &format!("/access-policies/{}", enc(id)),
        change,
    )
    .await
}

/// Delete an access policy with its grants. A refusal (for example a policy a role still uses) is the server's own words.
pub async fn remove_access_policy(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/access-policies/{}", enc(id))).await
}

/// Create a role; returns it.
pub async fn create(st: AppState, body: &NewRole) -> Result<Role, String> {
    send(st, "POST", "/roles", body).await
}

/// Change the name, the description and the key of a role; a refusal keeps its fields, so the page can say a refused key at its box
/// (issue #419).
pub async fn change(st: AppState, id: &str, change: &RoleChange) -> Result<(), Refused> {
    send_only_refused(st, "PATCH", &format!("/roles/{}", enc(id)), change).await
}

/// Require (or stop requiring) two-factor sign-in for the people who hold a role.
pub async fn set_two_factor(st: AppState, id: &str, on: bool) -> Result<(), String> {
    let change = RoleChange {
        require_two_factor: Some(on),
        ..RoleChange::default()
    };
    send_only(st, "PATCH", &format!("/roles/{id}"), &change).await
}

/// Replace the address list of a role (issue #1370): the networks its members may come from; an empty list clears it. A refusal keeps its
/// fields, so the page can say the server's reason under the list.
pub async fn set_addresses(st: AppState, id: &str, list: Vec<String>) -> Result<(), Refused> {
    let change = RoleChange {
        ip_allow: Some(list),
        ..RoleChange::default()
    };
    send_only_refused(st, "PATCH", &format!("/roles/{}", enc(id)), &change).await
}

/// Delete a role. When the signed-in person held it, the delete ended their sessions (#575) and the answer carries a new
/// access token for this one: the client keeps it (`api/after_save.rs`), so the next request does not first fail and renew.
pub async fn remove(st: AppState, id: &str) -> Result<(), String> {
    ask_maybe::<AccessToken>(st, "DELETE", &format!("/roles/{id}"))
        .await
        .map(|_| ())
}

/// Allow or deny a privilege (with optional columns).
pub async fn set_grant(st: AppState, body: &GrantBody) -> Result<(), String> {
    send_only(st, "POST", "/permissions", body).await
}

/// Remove the grant for (role, collection, privilege), if there is one. When the grants cannot be read, that is the answer: the caller
/// must not go on as if there were none.
pub async fn clear_grant(
    st: AppState,
    role: &str,
    coll: &str,
    privilege: &str,
) -> Result<(), String> {
    let found = grants(st)
        .await?
        .into_iter()
        .find(|g| g.role == role && g.collection == coll && g.privilege == privilege);
    match found {
        Some(g) => bare(st, "DELETE", &format!("/permissions/{}", g.id)).await,
        None => Ok(()),
    }
}

/// Create (`id` None) or change a row policy: its id.
pub async fn save_policy(st: AppState, id: Option<i64>, body: &PolicyBody) -> Result<i64, String> {
    let saved: Policy = match id {
        Some(i) => send(st, "PATCH", &format!("/policies/{i}"), body).await?,
        None => send(st, "POST", "/policies", body).await?,
    };
    Ok(saved.id)
}

pub async fn delete_policy(st: AppState, id: i64) -> Result<(), String> {
    bare(st, "DELETE", &format!("/policies/{id}")).await
}

/// What the signed-in person may do, by collection and system resource (`GET /users/me/abilities`, issue #544).
pub async fn abilities(st: AppState) -> Result<Abilities, String> {
    read(st, "/users/me/abilities").await
}

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;
