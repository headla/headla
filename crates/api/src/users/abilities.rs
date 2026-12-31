//! `/users/me/abilities` (issue #544): what the signed-in person may do, by collection and system resource, so the admin shows
//! only the areas, pages and buttons they can use. It is made by the decision every check of the server makes; the server still
//! refuses whatever is not allowed, so this answer only spares the person controls that would fail.

use crate::http::error::ApiResult;
use crate::http::extract::Auth;
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use headla_core::{ApiError, MaxLimit};
use headla_services::Abilities;
use headla_wire::access_abilities as wire;

pub fn routes() -> Router<AppState> {
    Router::new().route("/me/abilities", get(read))
}

/// The abilities as the API shows them, on a server whose answers hold at most `max` entries.
pub fn abilities_wire(a: &Abilities, max: MaxLimit) -> wire::Abilities {
    wire::Abilities {
        superuser: a.superuser,
        granted: a
            .granted
            .iter()
            .map(|(on, held)| wire::Granted {
                on: on.clone(),
                privileges: held.iter().map(|p| p.to_string()).collect(),
                read_fields: a.read_fields(on).map(<[String]>::to_vec),
                insert_fields: a.write_fields(on, "insert").map(<[String]>::to_vec),
                update_fields: a.write_fields(on, "update").map(<[String]>::to_vec),
            })
            .collect(),
        max_limit: max.entries(),
    }
}

#[utoipa::path(get, path = "/users/me/abilities", tag = "users", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access_abilities::Abilities>, description = "What the signed-in person may do: the privileges they hold on each collection and system resource, and the most entries one answer of this server holds (`max_limit`)"), (status = 403, description = "Not signed in")))]
pub async fn read(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let a = s.services.users.abilities(&acc).await?;
    // A failure to write the answer is the server's fault and is said so, never sent as an empty answer (no abilities at all).
    let shown = serde_json::to_value(abilities_wire(&a, s.edge.max_limit))
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Reply::data(shown))
}
