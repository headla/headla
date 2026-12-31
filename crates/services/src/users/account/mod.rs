//! AccountService: changes to the signed-in person's own account that need them to
//! authenticate again. Today that is the email address (see [`email`]): it is where a password
//! reset goes, so changing it is a step towards taking the account over (OWASP Authentication
//! Cheat Sheet, "Changing A User's Registered Email Address"; ASVS 5.0.0 V7.5.1, V6.3.7).

mod email;

pub use email::confirm_email_link;

use crate::auth::onetime::OneTime;
use crate::auth::reauth::Reauth;
use crate::auth::Limiter;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_db::{OneTimeRepository, SettingsRepository, UserRepository};
use std::sync::Arc;

pub struct AccountService {
    ctx: Arc<Context>,
    users: Arc<dyn UserRepository>,
    settings: Arc<dyn SettingsRepository>,
    one_time: OneTime,
    reauth: Arc<Reauth>,
    limiter: Arc<Limiter>,
}

crate::opaque_debug!(AccountService);

impl CrudService for AccountService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

impl AccountService {
    pub fn new(
        ctx: Arc<Context>,
        (users, settings, one_time): (
            Arc<dyn UserRepository>,
            Arc<dyn SettingsRepository>,
            Arc<dyn OneTimeRepository>,
        ),
        (reauth, limiter): (Arc<Reauth>, Arc<Limiter>),
    ) -> AccountService {
        AccountService {
            ctx,
            users,
            settings,
            one_time: OneTime::new(one_time),
            reauth,
            limiter,
        }
    }
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
