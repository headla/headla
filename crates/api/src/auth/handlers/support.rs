//! What the tests of the sign-in handlers share: the API state over a test environment's services, and the demo administrator.

use crate::http::edge::Edge;
use crate::http::state::AppState;
use headla_services::{Origin, Services};
use headla_testkit::ADMIN_PW;
use std::sync::Arc;

/// The API state over `services`.
pub fn state_over(services: Services) -> AppState {
    let services = Arc::new(services);
    let edge = Edge::standard(&services);
    AppState { services, edge }
}

/// The access token of the demo administrator, who signs in.
pub async fn admin_token(s: &AppState) -> String {
    let auth = &s.services.auth;
    let signed_in = auth.login("admin@example.com", ADMIN_PW, Origin::default());
    signed_in.await.expect("the sign-in").access_token
}
