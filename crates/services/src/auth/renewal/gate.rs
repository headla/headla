//! The renewal limit (issues #627, #749 and #751): guessing a refresh token is limited like a password. [`AuthService::renewal_gate`]
//! is the one place that locks an address for refresh tokens: it takes one attempt before the look-up (counted and checked in one
//! step, so a burst gets no more guesses than the same guesses one after another), so a locked address is refused for every token,
//! right or wrong (a limit that only counted unknown tokens would still answer a right guess).
//!
//! The renewals and sign-outs the gate lets through run on it, so none can skip the count. The look-up says what it found
//! ([`TokenMatch`]), and only a token that matches no session row, current or replaced, keeps the attempt as one failure for the
//! address (20 free, then 60 s doubling up to 15 min); every other answer gives it back, and so does a gate that is only dropped.
//! Requests without a known address share the key `unknown` with 5 free. A real token whose
//! session ended (a raise of the person's version after a role change, its timeouts) or was renewed (a cookie sent after the grace,
//! a second raced use from another tab, a token two renewals old) is refused as before and counts nothing, also when it is sent
//! again after the session was removed (issue #853): people behind one office address must not lock it after a role change for
//! many of them. A right token counts nothing and clears nothing.

use super::Renewal;
use crate::auth::session::Tokens;
use crate::auth::{tokens, AuthService, Counter, Taken};
use headla_core::*;
use headla_db::Spent;

/// The limiter scope of refresh tokens that are not known, counted per address (`auth/limiter`).
const RENEWAL: &str = "renewal";

/// The address of every request that came without one; no parsed client address can be this text.
const NO_ADDRESS: &str = "unknown";

/// What the look-up of a refresh token found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenMatch {
    /// No session holds the token, as its current token or as the one a renewal replaced: it counts.
    Unknown,
    /// No current session holds the token, and whether it was replaced or ended could not be read (logged): it counts as
    /// [`TokenMatch::Unknown`], so a fault opens no way around the limit, and only this case also tries the race grace.
    Unread,
    /// A renewal or a re-authentication replaced it (within the race grace or after it, up to the idle timeout).
    Replaced,
    /// The session of the token has ended: a raise of the person's version, an account that is no longer active, its timeouts, a
    /// sign-out; the token is known for the idle timeout after its session was removed (issue #853).
    Ended,
    /// The session's current token.
    Current,
}

impl TokenMatch {
    /// Whether the look-up keeps its attempt toward the address's limit: only a token no session is known to hold.
    pub fn counts(self) -> bool {
        matches!(self, TokenMatch::Unknown | TokenMatch::Unread)
    }
}

/// The answer of a token look-up and what it found; `found` is None when the look-up itself failed (nothing is known then).
#[derive(Debug)]
pub(crate) struct Looked<T> {
    pub answer: ApiResult<T>,
    pub found: Option<TokenMatch>,
}

impl<T> Looked<T> {
    pub fn new(answer: ApiResult<T>, found: TokenMatch) -> Looked<T> {
        Looked {
            answer,
            found: Some(found),
        }
    }

    /// The look-up failed with `e`: the answer is the fault, and it counts nothing.
    pub fn failed(e: ApiError) -> Looked<T> {
        Looked {
            answer: Err(e),
            found: None,
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Looked<U> {
        Looked {
            answer: self.answer.map(f),
            found: self.found,
        }
    }
}

/// One renewal or sign-out with a refresh token, let through by [`AuthService::renewal_gate`] with its attempt taken: it runs the
/// look-up and counts what it found. Take a gate only for a token that will be looked up: a request with no token, or one
/// refused before (the cross-site check), asks [`AuthService::renewal_refused`] instead and takes no attempt (issue #831), so
/// it never locks a shared address by itself. A gate taken on an address one failure short of its lock does lock it until
/// the look-up gives the attempt back: any request from the address in that moment is refused (the cost of counting first).
#[derive(Debug)]
pub struct RenewalGate<'a> {
    auth: &'a AuthService,
    taken: Taken,
    /// The address of the client, which the role of the session's person may be limited to (issue #1173).
    ip: Option<String>,
}

impl RenewalGate<'_> {
    /// [`AuthService::refresh`], counted.
    pub async fn refresh(self, refresh_token: &str) -> ApiResult<Tokens> {
        let gate = self.for_an_allowed_address(refresh_token).await?;
        let looked = gate.auth.renew_token(refresh_token).await;
        gate.counted(looked).await
    }

    /// The person and the session `refresh_token` could renew, to ask [`AuthService::panel_allowed`] about before the renewal replaces
    /// the token (issue #1251); None for a token that is nobody's, which the renewal refuses and counts. It uses nothing up. The address
    /// comes first (issue #1173): from one the person's roles may not be used from, this is the refusal, and nothing more is asked that
    /// could end the session.
    pub async fn person_of(&self, refresh_token: &str) -> ApiResult<Option<Caller>> {
        let digest = tokens::token_digest(refresh_token);
        let Some(held) = self.auth.sessions.holder(&digest).await? else {
            return Ok(None);
        };
        let ip = self.ip.as_deref();
        self.auth.check_address_of(&held.user, ip).await?;
        Ok(Some(Caller {
            user: Some(held.user),
            session: Some(held.session),
            ..Caller::anon()
        }))
    }

    /// [`AuthService::refresh_in_browser`], counted.
    pub async fn refresh_in_browser(
        self,
        refresh_token: &str,
        user_agent: Option<&str>,
    ) -> ApiResult<Renewal> {
        let gate = self.for_an_allowed_address(refresh_token).await?;
        let looked = gate.auth.renew_in_browser(refresh_token, user_agent).await;
        gate.counted(looked).await
    }

    /// This gate, when the person of `refresh_token` may use their roles from its address (issue #1173). Otherwise the refusal: the
    /// token is not looked up further, so the session, its token and the race grace stay as they are, and the attempt is given
    /// back, since a token that is somebody's is no guess.
    async fn for_an_allowed_address(self, refresh_token: &str) -> ApiResult<Self> {
        let allowed = self
            .auth
            .check_address_of_token(refresh_token, self.ip.as_deref());
        if let Err(e) = allowed.await {
            self.auth.limiter.give_back([self.taken]).await;
            return Err(e);
        }
        Ok(self)
    }

    /// [`AuthService::logout`], counted.
    pub async fn logout(self, refresh_token: &str) -> ApiResult<()> {
        let looked = self.auth.signed_out(refresh_token).await;
        self.counted(looked).await
    }

    /// The answer of the look-up, unchanged; a token that matches no session keeps the attempt as one failure for the address,
    /// every other look-up gives it back.
    async fn counted<T>(self, looked: Looked<T>) -> ApiResult<T> {
        let limiter = &self.auth.limiter;
        if looked.found.is_some_and(TokenMatch::counts) {
            limiter.keep([self.taken]).await;
        } else {
            limiter.give_back([self.taken]).await;
        }
        looked.answer
    }
}

/// The renewal counter of the client address `ip`; requests without a known address share one stricter key.
fn renewal_counter(ip: Option<&str>) -> Counter {
    match ip.unwrap_or(NO_ADDRESS) {
        NO_ADDRESS => Counter::address(RENEWAL, NO_ADDRESS).with_policy(PER_EMAIL),
        address => Counter::address(RENEWAL, address),
    }
}

impl AuthService {
    /// The first step of every renewal and sign-out with a refresh token from the client address `ip` (`None`: not known),
    /// before any token is read: one attempt is taken for the address, and "too many attempts" comes back while the address is
    /// locked, whatever the token. Renew or sign out on the gate it gives, which counts the look-up.
    pub async fn renewal_gate(&self, ip: Option<&str>) -> ApiResult<RenewalGate<'_>> {
        Ok(RenewalGate {
            auth: self,
            taken: self.limiter.take(&renewal_counter(ip)).await?,
            ip: ip.map(String::from),
        })
    }

    /// For a renewal or sign-out from `ip` that looks no token up (none was sent, or it failed the cross-site check): "too
    /// many attempts" while the address is locked, as for every request from it, and nothing is counted (issue #831).
    pub async fn renewal_refused(&self, ip: Option<&str>) -> ApiResult<()> {
        self.limiter.refuse_while_locked(&renewal_counter(ip)).await
    }

    /// Sign out by a refresh token: its session is removed, else `invalid_token`; and what the look-up found.
    pub(crate) async fn signed_out(&self, refresh_token: &str) -> Looked<()> {
        let digest = tokens::token_digest(refresh_token);
        match self.sessions.delete(&digest).await {
            Ok(true) => Looked::new(Ok(()), TokenMatch::Current),
            Ok(false) => {
                let found = self.replaced_or_unknown(&digest).await;
                Looked::new(Err(ApiError::invalid_token()), found)
            }
            Err(e) => Looked::failed(e),
        }
    }

    /// What a token digest no current session holds is: one a renewal or a re-authentication replaced, one whose session ended
    /// (both within the idle timeout, issue #853), or nothing. When that cannot be read it is [`TokenMatch::Unread`] (logged), which
    /// counts as unknown: a fault must not open a way around the limit.
    pub(super) async fn replaced_or_unknown(&self, digest: &str) -> TokenMatch {
        let idle = self.timeouts.get().await.idle_secs() as f64;
        match self.sessions.spent(digest, idle).await {
            Ok(Some(Spent::Replaced)) => TokenMatch::Replaced,
            Ok(Some(Spent::Ended)) => TokenMatch::Ended,
            Ok(None) => TokenMatch::Unknown,
            Err(e) => {
                tracing::warn!(
                    event = "renewal_lookup_failed",
                    error = %e,
                    "could not read whether a refresh token was replaced or ended"
                );
                TokenMatch::Unread
            }
        }
    }
}
