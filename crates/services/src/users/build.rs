//! Wiring of the users domain: the user service and the account service.

use super::{AccountService, UserService};
use crate::auth::{Limiter, Reauth};
use crate::shared::context::Context;
use headla_db::Repositories;
use std::sync::Arc;

/// The user service, wired to its repositories.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> UserService {
    UserService::new(
        ctx.clone(),
        repos.users.clone(),
        repos.sessions.clone(),
        repos.settings.clone(),
        repos.one_time.clone(),
    )
}

/// The account service, which asks the person to authenticate again (`reauth`) and counts wrong
/// attempts (`limiter`) with the auth domain.
pub(crate) fn build_account(
    ctx: &Arc<Context>,
    repos: &Repositories,
    (reauth, limiter): (Arc<Reauth>, Arc<Limiter>),
) -> AccountService {
    AccountService::new(
        ctx.clone(),
        (
            repos.users.clone(),
            repos.settings.clone(),
            repos.one_time.clone(),
        ),
        (reauth, limiter),
    )
}
