//! The API root and `/server/*`: ping, health, info, the OpenAPI document and the count of security events.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, MaybeAuth};
use crate::http::openapi::ApiDoc;
use crate::http::problem::{Problem, Unsent};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::settings::dto::{health_json, info_wire};
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use headla_core::ApiError as CoreError;
use headla_wire::system::{About, AboutLinks, EventCounts};
use serde_json::json;
use std::sync::LazyLock;
use utoipa::OpenApi;

/// Where the root points: the project line, and the OpenAPI document, which has every route (issue #1374).
const INFO: &str = "/server/info";
const OPENAPI: &str = "/server/openapi";

pub fn server() -> Router<AppState> {
    Router::new()
        .route("/ping", get(ping))
        .route("/health", get(health))
        .route("/info", get(info))
        .route("/openapi", get(openapi))
        .route("/security-events", get(security_events))
}

#[utoipa::path(get, path = "/", tag = "server", responses((status = 200, body = crate::http::openapi::Data<headla_wire::system::About>, description = "What this API is, the project's name, and the addresses of the OpenAPI document and of `/server/info`"), (status = 303, description = "A browser (`Accept: text/html`) is sent to the admin at `/admin/`")))]
pub async fn root(State(s): State<AppState>) -> ApiResult<Reply> {
    let about = About {
        name: "Headla headless CMS".into(),
        project: s.services.settings.project_name().await?,
        links: AboutLinks {
            info: INFO.into(),
            openapi: OPENAPI.into(),
        },
    };
    Ok(Reply::shape(&about))
}

#[utoipa::path(get, path = "/server/ping", tag = "server", responses((status = 200, body = String, content_type = "application/json", description = "pong")))]
pub async fn ping() -> Reply {
    Reply::Raw(StatusCode::OK, json!("pong"))
}

#[utoipa::path(get, path = "/server/health", tag = "server", responses((status = 200, body = headla_wire::settings::Health, description = "PostgreSQL and Redis status, with no `data` around it"), (status = 503, body = headla_wire::settings::Health, description = "PostgreSQL is down")))]
pub async fn health(State(s): State<AppState>) -> Reply {
    let h = s.services.settings.health().await;
    let status = if h.postgres {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    Reply::Raw(status, health_json(&h))
}

#[utoipa::path(get, path = "/server/security-events", tag = "server", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::system::EventCounts>, description = "How many security events of each kind this process has logged since it started (needs a select grant on headla:settings without a column list)"), (status = 403, description = "Not allowed")))]
pub async fn security_events(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    s.services.settings.require_all(&acc).await?;
    let counts: EventCounts = crate::http::middleware::counts().into_iter().collect();
    Ok(Reply::shape(&counts))
}

#[utoipa::path(get, path = "/server/info", tag = "server", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::settings::ServerInfo>, description = "The project's name and whether it is a demo, for everybody; `version`, `storage` and `cache` only with a select grant on headla:settings without a column list. A refused token gets the answer for everybody")))]
pub async fn info(State(s): State<AppState>, MaybeAuth(who): MaybeAuth) -> ApiResult<Response> {
    let name = s.services.settings.project_name().await?;
    let details = match &who {
        Ok(acc) => s.services.settings.may_know_the_server(acc).await?,
        Err(_) => false,
    };
    let info = info_wire(name, s.services.settings.is_demo().await, details);
    let mut answer = Reply::shape(&info).into_response();
    if let Err(refused) = who {
        let refused = Unsent(Problem::of(&refused.0));
        answer.extensions_mut().insert(refused);
    }
    Ok(answer)
}

/// The document as it is sent, written once: it is large and anybody may ask for it.
static DOCUMENT: LazyLock<Result<String, String>> =
    LazyLock::new(|| ApiDoc::openapi().to_json().map_err(|e| e.to_string()));

#[utoipa::path(get, path = "/server/openapi", tag = "server", responses((status = 200, body = crate::http::openapi::Object, content_type = "application/openapi+json", description = "This OpenAPI document: every route of the API. It names the major version only")))]
pub async fn openapi() -> ApiResult<Response> {
    let document = DOCUMENT.as_ref().map_err(CoreError::internal)?;
    let media = [(header::CONTENT_TYPE, "application/openapi+json")];
    Ok((media, document.as_str()).into_response())
}
