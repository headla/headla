//! Wiring of the auth domain: sign-in, the second factor, the list of sessions, API tokens and the first-run
//! setup share the repositories, the limiter of wrong attempts and the verifier of codes.

use super::reauth::Reauth;
use super::sessions::SessionService;
use super::setup::SetupService;
use super::twofactor::{TwoFactorChecks, TwoFactorRepos, TwoFactorService, Verifier};
use super::{api_tokens::ApiTokenService, AuthRepos, AuthService, Limiter};
use crate::shared::context::Context;
use headla_db::Repositories;
use headla_secrets::{Keyring, SecretBox};
use std::sync::Arc;

/// The services of the auth domain, and the pieces the users domain shares with them.
pub(crate) struct Built {
    pub auth: AuthService,
    pub two_factor: TwoFactorService,
    pub sessions: SessionService,
    pub api_tokens: ApiTokenService,
    pub setup: SetupService,
    pub reauth: Arc<Reauth>,
    pub limiter: Arc<Limiter>,
}

/// The repositories sign-in, recovery and device notices use.
fn auth_repos(r: &Repositories) -> AuthRepos {
    AuthRepos {
        users: r.users.clone(),
        sessions: r.sessions.clone(),
        api_tokens: r.api_tokens.clone(),
        devices: r.devices.clone(),
        one_time: r.one_time.clone(),
        settings: r.settings.clone(),
        identities: r.identities.clone(),
        providers: r.providers.clone(),
        flows: r.flows.clone(),
    }
}

/// Wire the auth domain. `keys` sign the access tokens and seal the two-factor secrets.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories, keys: &Keyring) -> Built {
    let totp_box = SecretBox::with_keys(keys, "totp-secret");
    let verifier =
        Arc::new(Verifier::new(repos.two_factor.clone(), totp_box).with_clock(ctx.clock.clone()));
    let auth = AuthService::new(ctx.clone(), auth_repos(repos), keys, verifier.clone());
    let limiter = auth.limiter();
    let reauth = Arc::new(Reauth::new(
        repos.users.clone(),
        verifier.clone(),
        limiter.clone(),
    ));
    let two_factor = TwoFactorService::new(
        ctx.clone(),
        TwoFactorRepos {
            users: repos.users.clone(),
            sessions: repos.sessions.clone(),
            settings: repos.settings.clone(),
            two_factor: repos.two_factor.clone(),
        },
        TwoFactorChecks {
            verifier,
            limiter: limiter.clone(),
            reauth: reauth.clone(),
        },
    );
    Built {
        sessions: SessionService::new(
            ctx.clone(),
            repos.users.clone(),
            repos.sessions.clone(),
            reauth.clone(),
        ),
        api_tokens: ApiTokenService::new(ctx.clone(), repos.api_tokens.clone()),
        setup: SetupService::new(ctx.clone(), repos.setup.clone()),
        auth,
        two_factor,
        reauth,
        limiter,
    }
}
