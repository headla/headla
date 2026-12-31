//! AuthService: sign-in (Argon2id passwords, an optional second factor, JWT access tokens,
//! stored refresh tokens, rate limits), sessions and turning a bearer token (JWT or API
//! token) into a caller.
//!
//! Every sign-in failure looks the same from outside (one message, one status,
//! and the same work for an unknown email as for a wrong password); the real
//! reason goes to the log and the activity list.
//!
//! An access token names its session and the user's token version. A request is refused
//! when the session is gone (signed out, or ended by a password change) or the version is
//! older than the user's (a password change or a suspension), so ending a session also ends
//! the access tokens it made, not only the refresh token.

mod after_save;
pub mod api_limiter;
pub mod api_tokens;
mod bounded;
pub mod breach;
mod build;
mod change;
mod devices;
pub mod engine;
pub mod factors;
mod limiter;
mod lock;
mod login;
pub mod methods;
mod network;
pub(crate) mod onetime;
mod panel;
pub mod password_check;
pub(crate) mod passwords;
pub mod providers;
mod raised;
pub(crate) mod reauth;
mod recovery;
mod renewal;
mod session;
pub mod sessions;
pub mod setup;
mod timeouts;
mod tokens;
pub mod twofactor;

pub use after_save::SessionAfterSave;
pub(crate) use build::build;
pub use change::Changed;
pub use engine::MethodInfo;
pub use limiter::{address, Counter, Limiter, Taken, Verdict};
pub use login::SignInRequest;
pub use passwords::{hash_password, verify_password};
pub use providers::{
    Begun, Finished, Fresh, Intent, Methods, Params, ProviderChange, ProviderView,
};
pub use raised::OwnRaise;
pub use reauth::{Need, Proof, Reauth, SCOPE as REAUTH_SCOPE};
pub use recovery::{set_password_link, RESET_FLOOR};
pub use renewal::{Renewal, RenewalGate, RACE_GRACE_SECS};
pub use session::{Rotation, Tokens};
pub(crate) use tokens::token_digest;

use crate::auth::onetime::OneTime;
use crate::auth::twofactor::Verifier;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_core::*;
use headla_db::{
    ApiTokenRepository, DeviceRepository, FlowRepository, IdentityRepository, OneTimeRepository,
    ProviderRepository, SessionRepository, SettingsRepository, UserRepository,
};
use headla_secrets::Keyring;
use serde_json::json;
use std::sync::Arc;

/// Where a request came from: the client address and the request's reference.
#[derive(Clone, Debug, Default)]
pub struct Origin {
    pub ip: Option<String>,
    pub request: Option<String>,
    /// The browser's `User-Agent`, to tell a new device from one seen before and to name
    /// the session in the list of sessions.
    pub user_agent: Option<String>,
}

impl Origin {
    /// The address the limits count: the client's, or `unknown` when there is none.
    pub fn ip_or_unknown(&self) -> String {
        self.ip.clone().unwrap_or_else(|| "unknown".into())
    }

    /// The caller a request from here makes when nobody is known: this address, client and request.
    pub fn anonymous_caller(&self) -> Caller {
        Caller {
            ip: self.ip.clone(),
            agent: self.user_agent.clone(),
            request: self.request.clone(),
            ..Caller::anon()
        }
    }

    /// The caller a request from here makes for person `user`: their id, this address and this request.
    pub fn caller_for(&self, user: &str) -> Caller {
        Caller {
            user: Some(user.to_string()),
            ip: self.ip.clone(),
            agent: self.user_agent.clone(),
            request: self.request.clone(),
            ..Caller::anon()
        }
    }
}

/// The repositories sign-in, recovery and tokens work on.
pub struct AuthRepos {
    pub users: Arc<dyn UserRepository>,
    pub sessions: Arc<dyn SessionRepository>,
    pub api_tokens: Arc<dyn ApiTokenRepository>,
    pub devices: Arc<dyn DeviceRepository>,
    pub one_time: Arc<dyn OneTimeRepository>,
    pub settings: Arc<dyn SettingsRepository>,
    pub identities: Arc<dyn IdentityRepository>,
    pub providers: Arc<dyn ProviderRepository>,
    pub flows: Arc<dyn FlowRepository>,
}

crate::opaque_debug!(AuthRepos);

pub struct AuthService {
    pub(super) ctx: Arc<Context>,
    pub(super) users: Arc<dyn UserRepository>,
    pub(super) sessions: Arc<dyn SessionRepository>,
    api_tokens: Arc<dyn ApiTokenRepository>,
    pub(super) devices: Arc<dyn DeviceRepository>,
    pub(super) one_time: OneTime,
    pub(super) settings: Arc<dyn SettingsRepository>,
    pub(super) limiter: Arc<Limiter>,
    pub(super) verifier: Arc<Verifier>,
    /// The sign-in providers: their settings, the people linked to them and the sign-ins in flight.
    pub(crate) providers: providers::Providers,
    timeouts: timeouts::Timeouts,
    /// The key access tokens are signed with: derived from the server secret, used for nothing else.
    keys: tokens::TokenKeys,
    /// Who access tokens are for: the public address of this project.
    audience: String,
}

crate::opaque_debug!(AuthService);

impl CrudService for AuthService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// Why a sign-in was rejected, if it was. Only the log and the activity list see this.
fn rejection(user: &Option<User>, password_ok: bool) -> Option<&'static str> {
    match user {
        None => Some("unknown_email"),
        Some(_) if !password_ok => Some("wrong_password"),
        Some(u) if u.status != "active" => Some("account_not_active"),
        Some(_) => None,
    }
}

/// The email as it may be written down: only when it looks like one, because
/// people sometimes type their password into that box.
fn writable(email: &str) -> String {
    let email = email.trim();
    // A control character (a line break, an escape) never passes: the text goes to the log (CWE-117).
    let plain = !email.contains(char::is_whitespace) && !email.chars().any(char::is_control);
    if email.contains('@') && email.len() <= headla_mail::MAX_ADDRESS_LEN && plain {
        email.to_lowercase()
    } else {
        "(not an email address)".into()
    }
}

impl AuthService {
    pub fn new(
        ctx: Arc<Context>,
        repos: AuthRepos,
        keys: &Keyring,
        verifier: Arc<Verifier>,
    ) -> AuthService {
        let limiter = Arc::new(Limiter::new(ctx.cache.clone()));
        // Build the dummy hash now, so the first sign-in with an unknown email
        // takes no longer than any other (no timing hint about accounts).
        let _ = passwords::dummy_hash();
        let (public_url, hosts) = (ctx.public_url.clone(), ctx.hosts.clone());
        AuthService {
            audience: ctx.public_url.trim_end_matches('/').to_string(),
            keys: tokens::TokenKeys::new(keys),
            timeouts: timeouts::Timeouts::new(repos.settings.clone()),
            ctx,
            users: repos.users,
            sessions: repos.sessions,
            api_tokens: repos.api_tokens,
            devices: repos.devices,
            one_time: OneTime::new(repos.one_time),
            settings: repos.settings,
            limiter,
            verifier,
            providers: providers::Providers::new(
                (repos.providers, repos.identities, repos.flows),
                headla_secrets::SecretBox::with_keys(keys, providers::SECRET_PURPOSE),
                Arc::new(providers::NetHttp::new(hosts)),
                &public_url,
            ),
        }
    }

    /// The rate limiter, shared with the other services that count wrong attempts.
    pub fn limiter(&self) -> Arc<Limiter> {
        self.limiter.clone()
    }

    /// Record a rejected sign-in: the real reason in the log and the activity list
    /// (never the password), and one more failure for the rate limit.
    async fn rejected(&self, reason: &str, email: &str, user: Option<&User>, from: &Origin) {
        self.rejected_in(reason, email, user, (from, None)).await;
    }

    /// [`AuthService::rejected`] in a sign-in that took its attempts before the proof (`kept`, issue #749): those attempts
    /// are kept as the failure, and none is counted again.
    async fn rejected_in(
        &self,
        reason: &str,
        email: &str,
        user: Option<&User>,
        (from, kept): (&Origin, Option<&login::Kept>),
    ) {
        let ip = from.ip.clone().unwrap_or_else(|| "unknown".into());
        match kept {
            Some(kept) => kept.keep(),
            None => self.limiter.count_failure(&ip, email).await,
        }
        let shown = writable(email);
        tracing::warn!(reason, email = %shown, ip = %ip, request = ?from.request, "sign-in failed");
        let who = from.anonymous_caller();
        let mut audit = Audit::new(&who, "login_failed", "users", user.map_or("", |u| &u.id));
        audit.user = user.map(|u| u.id.clone());
        audit.after = Some(json!({"reason": reason, "email": shown}));
        if let Err(e) = self.users.log_event(audit).await {
            tracing::error!(error = %e, "could not record a failed sign-in");
        }
        if let Some(account) = user.filter(|_| lock::COUNTED.contains(&reason)) {
            self.count_failed_sign_in(account, from).await;
        }
    }
}

#[cfg(test)]
#[path = "account_lock_tests.rs"]
mod account_lock_tests;
#[cfg(test)]
mod lock_lift_tests;
#[cfg(test)]
mod lock_mail_tests;
#[cfg(test)]
mod network_tests;
#[cfg(test)]
mod origin_tests;
#[cfg(test)]
mod password_renewal_tests;
#[cfg(test)]
mod renewal_tests;
#[cfg(test)]
mod security_tests;
#[cfg(test)]
mod session_security_tests;
#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
#[cfg(test)]
mod timeout_tests;
