//! The start of the tests of what an access policy holds and who may have it.

use super::{access_token, Services};
use headla_core::Caller;
use headla_testkit::{Env, ADMIN_PW};
use std::sync::Arc;

/// The services of `env`, the administrator's token and the id of a new policy.
pub async fn with_policy(env: &Env) -> (Services, String, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    let sys = Caller::system(None);
    let made = s.roles.create_access_policy("Reviewing", "", &sys).await;
    (s, admin, made.unwrap_or_else(|e| panic!("{e:?}")).policy.id)
}
