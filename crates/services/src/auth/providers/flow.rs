//! The two halves of a redirect (RFC 9700, OpenID Connect Core 3.1): `begin` makes the `state`, the `nonce` and the PKCE verifier, keeps them
//! (the digest of the state only) and gives the address to send the person to; `finish` takes the flow back by the state the provider
//! returned (once, and before it expires), then exchanges the code and says who the person is. Nothing the provider sends is trusted
//! until the state is known and the token has passed.

use super::settings::Providers;
use super::{github, oidc, pkce, Fail, Kind, Preset, ProviderConfig};
use crate::auth::token_digest;
use headla_core::*;
use headla_db::Flow;

/// How long the person has to come back from the provider.
pub const FLOW_SECONDS: u64 = 600;

/// A flow that began: where to send the person, and the secret to keep in a cookie of their browser until they come back.
#[derive(Debug, Clone)]
pub struct Begun {
    pub url: String,
    pub binding: String,
}

/// What the provider sent to the callback.
#[derive(Debug, Default, Clone)]
pub struct Params {
    pub code: String,
    pub state: String,
    pub error: String,
}

/// What a person is doing with a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Signing in (or signing up).
    SignIn,
    /// Linking the provider to the account of a signed-in person.
    Link,
    /// Proving again, with a provider the account has, who the person is (to link, unlink or add a password).
    Fresh,
}

impl Intent {
    pub fn word(self) -> &'static str {
        match self {
            Intent::SignIn => "sign_in",
            Intent::Link => "link",
            Intent::Fresh => "fresh",
        }
    }

    pub fn parse(word: &str) -> Option<Intent> {
        [Intent::SignIn, Intent::Link, Intent::Fresh]
            .into_iter()
            .find(|i| i.word() == word)
    }
}

/// What a failed flow tells the person: one thing, whatever went wrong; the log has the reason.
pub(crate) fn refused(provider: &str, why: Fail) -> ApiError {
    tracing::warn!(provider, reason = why.0, "a sign-in with a provider failed");
    ApiError::invalid_payload("The sign-in with the provider could not be finished. Try again.")
}

impl Providers {
    /// Start a flow: store it and return the address to send the person to.
    pub(super) async fn begin(
        &self,
        (cfg, preset): (&ProviderConfig, &Preset),
        (intent, user, remember): (Intent, Option<&str>, bool),
    ) -> ApiResult<Begun> {
        let (state, nonce, verifier) = (random_token(), random_token(), random_token());
        let binding = random_token();
        let challenge = pkce::challenge(&verifier);
        let base = cfg.issuer_or(preset).to_string();
        let url = match preset.kind {
            Kind::Oidc => {
                let d = oidc::discover(self.http.as_ref(), &base)
                    .await
                    .map_err(|f| refused(&cfg.id, f))?;
                oidc::authorize_url(&d, (cfg, preset), (&state, &nonce, &challenge))
            }
            Kind::GitHub => github::authorize_url(&base, cfg, (&state, &challenge)),
        };
        let flow = Flow {
            provider: cfg.id.clone(),
            intent: intent.word().into(),
            nonce,
            verifier,
            user_id: user.map(str::to_string),
            remember,
            binding_hash: token_digest(&binding),
        };
        self.flows
            .create(&token_digest(&state), &flow, FLOW_SECONDS)
            .await?;
        Ok(Begun { url, binding })
    }

    /// Finish a flow: the flow of this `state`, and who the provider says the person is.
    pub(super) async fn finish(
        &self,
        (cfg, preset): (&ProviderConfig, &Preset),
        (params, binding): (&Params, &str),
    ) -> ApiResult<(Flow, oidc::Verified)> {
        let id = cfg.id.as_str();
        if params.state.is_empty() || params.state.len() > 256 {
            return Err(refused(id, Fail("there is no state")));
        }
        let flow = self.flows.take(&token_digest(&params.state)).await?;
        let Some(flow) = flow.filter(|f| f.provider == id) else {
            return Err(refused(
                id,
                Fail("the state is not one of a sign-in in flight"),
            ));
        };
        // Only the browser that began the sign-in may finish it: a code and a state carried to another browser are of no use.
        if binding.is_empty() || token_digest(binding) != flow.binding_hash {
            return Err(refused(
                id,
                Fail("the browser is not the one that began the sign-in"),
            ));
        }
        if !params.error.is_empty() {
            return Err(refused(id, Fail("the provider reported an error")));
        }
        if params.code.is_empty() || params.code.len() > 2048 {
            return Err(refused(id, Fail("there is no code")));
        }
        let base = cfg.issuer_or(preset).to_string();
        let found = match preset.kind {
            Kind::Oidc => {
                let http = self.http.as_ref();
                let d = oidc::discover(http, &base)
                    .await
                    .map_err(|f| refused(id, f))?;
                oidc::exchange(
                    http,
                    &d,
                    (cfg, preset),
                    (&params.code, &flow.verifier, &flow.nonce),
                )
                .await
            }
            Kind::GitHub => {
                github::exchange(
                    self.http.as_ref(),
                    &base,
                    cfg,
                    (&params.code, &flow.verifier),
                )
                .await
            }
        };
        let verified = found.map_err(|f| refused(id, f))?;
        Ok((flow, verified))
    }
}
