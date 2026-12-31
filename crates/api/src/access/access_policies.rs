//! `/access-policies` (issue #1118): named sets of permissions. List, make, read, change and delete; every route needs its privilege on
//! `headla:roles`. `/roles/{id}/access-policies/{policy}` attaches one to a role and detaches it (issue #1368; the route is in `roles()` of
//! `handlers.rs`). The row policies are at `/policies` (`handlers.rs`).

use super::dto::{access_policy_wire, role_json};
use crate::http::extract::Lang;
use crate::http::prelude::*;
use axum::routing::get;
use headla_core::AccessPolicyPatch;
use headla_wire::access::{AccessPolicyChange, NewAccessPolicy};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(read).patch(update).delete(remove))
}

#[utoipa::path(get, path = "/access-policies", tag = "roles", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::access::AccessPolicy>, description = "Every access policy, by name")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let list = s.services.roles.access_policies(&acc).await?;
    let shown: Vec<_> = list.iter().map(access_policy_wire).collect();
    Ok(Reply::shape(&shown))
}

#[utoipa::path(post, path = "/access-policies", tag = "roles", request_body = NewAccessPolicy, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::AccessPolicy>, description = "The new access policy, with no permissions"), (status = 409, description = "A role or an access policy has that name")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<NewAccessPolicy>,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    let made = roles.create_access_policy(&b.name, &b.description, &acc);
    Ok(Reply::shape(&access_policy_wire(&made.await?)))
}

#[utoipa::path(get, path = "/access-policies/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::AccessPolicy>, description = "One access policy"), (status = 404, description = "No such access policy")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    let policy = s.services.roles.access_policy(&id, &acc).await?;
    Ok(Reply::shape(&access_policy_wire(&policy)))
}

#[utoipa::path(patch, path = "/access-policies/{id}", tag = "roles", request_body = AccessPolicyChange, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::AccessPolicy>, description = "The access policy after the change"), (status = 404, description = "No such access policy"), (status = 409, description = "A role or another access policy has that name")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<AccessPolicyChange>,
) -> ApiResult<Reply> {
    let patch = AccessPolicyPatch {
        name: b.name,
        description: b.description,
    };
    let roles = &s.services.roles;
    let policy = roles.update_access_policy(&id, &patch, &acc).await?;
    Ok(Reply::shape(&access_policy_wire(&policy)))
}

#[utoipa::path(delete, path = "/access-policies/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Deleted, with its grants and row policies"), (status = 404, description = "No such access policy"), (status = 409, description = "The access policy is attached to a role; the answer names every such role")))]
pub async fn remove(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.roles.delete_access_policy(&id, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(put, path = "/roles/{id}/access-policies/{policy}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path, description = "The id or key of the role"), ("policy" = String, Path, description = "The id of the access policy")), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Role>, description = "The role with the access policy attached, also when it was before"), (status = 404, description = "No such role or no such access policy"), (status = 422, description = "The public role, the signed-in role and the Administrator role take no access policy")))]
pub async fn attach(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((id, policy)): Path<(String, String)>,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    roles.attach_access_policy(&id, &policy, &acc).await?;
    Ok(Reply::data(role_json(&roles.find(&id).await?, lang)))
}

#[utoipa::path(delete, path = "/roles/{id}/access-policies/{policy}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path, description = "The id or key of the role"), ("policy" = String, Path, description = "The id of the access policy")), responses((status = 204, description = "The role does not have the access policy, also when it had not before"), (status = 404, description = "No such role or no such access policy"), (status = 422, description = "The public role, the signed-in role and the Administrator role take no access policy")))]
pub async fn detach(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((id, policy)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    roles.detach_access_policy(&id, &policy, &acc).await?;
    Ok(Reply::NoContent)
}
