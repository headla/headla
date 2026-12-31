//! Headla's REST API on axum, grouped by domain (the folders of `ARCHITECTURE.md`): each domain has its routes
//! (`mod.rs`), its handlers (`handlers`) and the bodies it sends and receives (`dto`); the plumbing every
//! domain uses (extractors, the `Caller`, tower middleware, the problem document, the state) is in `http`.

pub mod access;
pub mod activity;
pub mod auth;
pub mod automations;
pub mod files;
pub mod http;
pub mod items;
pub mod jobs;
pub mod model;
pub mod search;
pub mod settings;
pub mod system;
pub mod users;

pub use http::edge::Edge;
pub use http::error::{ApiError, ApiResult};
pub use http::openapi::ApiDoc;
pub use http::state::AppState;

use axum::Router;

/// The API on `state`, with `extra` routes (the web admin) served next to it.
/// The API layers (request id, tracing, CORS, security headers, body limit, panic handler) and
/// the rate limit wrap the API routes only.
pub fn router(state: AppState, extra: Router<AppState>) -> Router {
    let api = http::middleware::api_layers(
        http::routes::routes()
            .fallback(http::routes::not_found)
            .method_not_allowed_fallback(http::routes::method_not_allowed)
            .layer(axum::middleware::from_fn(
                http::middleware::unknown_is_a_visitor,
            ))
            .layer(axum::middleware::from_fn(http::middleware::given_once))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                auth::handlers::providers::land_when_refused,
            ))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                http::middleware::require_setup,
            ))
            .layer(axum::middleware::from_fn(http::middleware::landing))
            // Inside the rate limit: a request whose body stood still or was too large, or whose old keys could
            // not be read, counts like any other.
            .layer(axum::middleware::from_fn(http::middleware::refuse_unread))
            .layer(axum::middleware::from_fn(
                http::middleware::refuse_slow_body,
            ))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                http::middleware::rate_limit,
            )),
        &state.edge.origins,
    )
    .layer(axum::middleware::from_fn_with_state(
        state.clone(),
        http::middleware::security_events,
    ));
    let inner: Router = extra
        // The API has this layer further in. Here an address that is too long, or that has no place for its request, is refused on every route.
        .layer(axum::middleware::from_fn(http::middleware::refuse_unread))
        .merge(api)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            http::middleware::strict_transport_security,
        ))
        .with_state(state.clone());
    // An address with too many open requests is let in no further (`middleware/open.rs`). Old keys of renamed collections and fields are read
    // before routing: the path decides the route. Everything a request does up to its answer has the time limit for database
    // queries; what the body of an answer still reads (the later batches of an export) has it for the wait for a lock alone (`headla_db::in_long_read`). A visitor has connections of their own, and so has a sign-in
    // (`headla_db::for_caller`).
    Router::new().fallback(move |req: axum::extract::Request| {
        let whose = http::middleware::whose(&state, &req);
        let answer = http::middleware::admit(state.clone(), inner.clone(), req);
        headla_services::in_request_of(whose, answer)
    })
}

#[cfg(test)]
mod debug_tests;
