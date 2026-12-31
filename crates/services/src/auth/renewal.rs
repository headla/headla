//! Renewing a session with its refresh token (issue #418). A refresh token works once: the renewal replaces it, and the API's
//! renewal refuses the replaced one at once. A browser can race itself: when the person leaves or reloads a page while the server
//! renews the session, the answer with the new cookie is still on its way when the next page sends the replaced cookie. For
//! [`RACE_GRACE_SECS`] after the renewal, from the browser the session was made in (the same `User-Agent`), the replaced token gives
//! an access token of the same session and no new refresh token, so the cookie the browser keeps is the new one. It does so once:
//! the first raced use ends the grace, so a copied cookie and `User-Agent` give one access token at most, and a second raced use is
//! refused. A re-authentication, signing out or ending the session leaves no grace.
//!
//! A session renews only while it carries its person's current token version (issue #573): raising the version ends every session
//! of the person, for both renewals and within the grace, and the refused session's row is removed.
//!
//! Guessing a refresh token is limited like a password (issues #627, #749 and #751): see [`gate`]. The attempt is taken before the
//! look-up, and only a token that matches no session, current, replaced or ended (issue #853), keeps it toward the address's limit.
//!
//! The token is used last (issues #1251 and #1398): the account and the roles are read and the new access token is signed before the one
//! statement that replaces the token or uses up the grace ([`AuthService::used`]). That statement checks the session once more and
//! nothing is read after it, so a read that fails leaves the token sent as it was, and the client tries again.
//!
//! The gate also refuses a person whose role may not be used from the address of the request (issue #1173), before the renewal here
//! begins. Every request comes through the gate; [`AuthService::refresh`] alone knows no address and does not check one.

use super::session::Tokens;
use super::tokens;
use super::AuthService;
use crate::users::account_of;
use headla_core::*;
use headla_db::{Attempt, Race, Renew};
use std::future::Future;

#[cfg(test)]
mod found_tests;
mod gate;
pub use gate::RenewalGate;
use gate::{Looked, TokenMatch};

/// Seconds a replaced refresh token still gives the same browser an access token.
pub const RACE_GRACE_SECS: i64 = 20;

/// How often a renewal reads the account again when a change of the person's own moved the session after the read before.
const TRIES: usize = 3;

/// The token version given for a token that nobody held when it was read: no session carries it, so the token is never used for it.
const NO_VERSION: i64 = i64::MIN;

/// What a browser's renewal gives.
pub enum Renewal {
    /// The token was renewed: a new access token and a new refresh token.
    New(Tokens),
    /// The token was replaced a moment ago by a renewal of the same browser: an access token only.
    Raced(String),
}

impl std::fmt::Debug for Renewal {
    /// The access token is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Renewal::New(t) => f.debug_tuple("New").field(t).finish(),
            Renewal::Raced(_) => f.debug_tuple("Raced").field(&"[redacted]").finish(),
        }
    }
}

/// An access token made for the holder of a refresh token before that token is used, and the token version it carries.
struct Ready {
    access_token: String,
    version: i64,
}

impl AuthService {
    /// Renew a session with its refresh token: a new access token and a new refresh token; the one sent stops working.
    pub async fn refresh(&self, refresh_token: &str) -> ApiResult<Tokens> {
        self.renew_token(refresh_token).await.answer
    }

    /// The renewal of the web admin, which sends its refresh token as a cookie: as [`AuthService::refresh`], and within the grace a
    /// token the same browser's renewal replaced gives an access token only.
    pub async fn refresh_in_browser(
        &self,
        refresh_token: &str,
        user_agent: Option<&str>,
    ) -> ApiResult<Renewal> {
        self.renew_in_browser(refresh_token, user_agent)
            .await
            .answer
    }

    /// [`AuthService::refresh`], and what the look-up found.
    async fn renew_token(&self, refresh_token: &str) -> Looked<Tokens> {
        let idle = self.timeouts.get().await.idle_secs() as f64;
        let next = random_token();
        let (old_hash, new_hash) = (
            tokens::token_digest(refresh_token),
            tokens::token_digest(&next),
        );
        let renew = |version| {
            self.sessions.renew(Renew {
                old_hash: &old_hash,
                new_hash: &new_hash,
                ttl_secs: idle,
                idle_secs: idle,
                grace_secs: RACE_GRACE_SECS as f64,
                version,
            })
        };
        let used = match self.used(&old_hash, renew).await {
            Ok(used) => used,
            Err(e) => return Looked::failed(e),
        };
        let (access_token, renewed) = match used {
            Attempt::Done(done) => done,
            Attempt::Expired => {
                return Looked::new(Err(ApiError::token_expired()), TokenMatch::Ended)
            }
            Attempt::Ended => {
                return Looked::new(Err(ApiError::invalid_token()), TokenMatch::Ended)
            }
            _ => {
                let found = self.replaced_or_unknown(&old_hash).await;
                return Looked::new(Err(ApiError::invalid_token()), found);
            }
        };
        let tokens = Tokens {
            access_token,
            expires: ACCESS_TOKEN_TTL_MS,
            refresh_token: next,
            refresh_secs: renewed.secs as i64,
            persistent: renewed.persistent,
        };
        Looked::new(Ok(tokens), TokenMatch::Current)
    }

    /// Make the access token for the holder of the refresh token `digest`, then use that token with `attempt`, which is given the token
    /// version the access token carries; the access token and what the use gave. When a change of the person's own moved the session to
    /// a new version in between, nothing was used, and both are done again; after [`TRIES`] of them it is a fault that keeps the token.
    async fn used<T, F>(
        &self,
        digest: &str,
        attempt: impl Fn(i64) -> F,
    ) -> ApiResult<Attempt<(String, T)>>
    where
        F: Future<Output = ApiResult<Attempt<T>>>,
    {
        for _ in 0..TRIES {
            let ready = self.ready(digest).await?;
            let version = ready.as_ref().map_or(NO_VERSION, |ready| ready.version);
            return Ok(match (attempt(version).await?, ready) {
                (Attempt::Moved, _) => continue,
                (Attempt::Done(done), Some(ready)) => Attempt::Done((ready.access_token, done)),
                (Attempt::Expired, _) => Attempt::Expired,
                (Attempt::Ended, _) => Attempt::Ended,
                (Attempt::Unknown | Attempt::Done(_), _) => Attempt::Unknown,
            });
        }
        Err(ApiError::internal(
            "the session changed during each try to renew it",
        ))
    }

    /// The access token for the person whose session holds the token `digest`, as their account is now; None when no session holds it.
    async fn ready(&self, digest: &str) -> ApiResult<Option<Ready>> {
        let Some(held) = self.sessions.holder(digest).await? else {
            return Ok(None);
        };
        let Some(user) = account_of(&*self.users, &held.user).await? else {
            return Ok(None);
        };
        Ok(Some(Ready {
            access_token: self.access_token_for(&user, &held.session).await?,
            version: user.token_version,
        }))
    }

    /// [`AuthService::refresh_in_browser`], and what the look-up found: only a replaced token can be a raced one. A token whose
    /// spent record could not be read ([`TokenMatch::Unread`], issue #853) tries the grace too, since it may be a replaced one; a
    /// raced use found that way is a replaced token, and one that is not keeps the renewal's answer and counts. A token known to
    /// be unknown never tries the grace, so a guess costs no extra write.
    async fn renew_in_browser(
        &self,
        refresh_token: &str,
        user_agent: Option<&str>,
    ) -> Looked<Renewal> {
        let looked = self.renew_token(refresh_token).await;
        let found = looked.found;
        if !matches!(found, Some(TokenMatch::Replaced | TokenMatch::Unread)) {
            return looked.map(Renewal::New);
        }
        match (self.raced(refresh_token, user_agent).await, found) {
            (Ok(raced), _) => Looked::new(Ok(raced), TokenMatch::Replaced),
            (Err(e), Some(TokenMatch::Replaced)) => Looked::new(Err(e), TokenMatch::Replaced),
            (Err(e), _) => {
                if !matches!(e, ApiError::InvalidToken) {
                    tracing::warn!(
                        event = "renewal_grace_failed",
                        error = %e,
                        "could not try the race grace for a refresh token whose spent record was not read"
                    );
                }
                looked.map(Renewal::New)
            }
        }
    }

    async fn raced(&self, refresh_token: &str, user_agent: Option<&str>) -> ApiResult<Renewal> {
        let agent = kept_agent(user_agent.unwrap_or(""));
        if agent.is_empty() {
            return Err(ApiError::invalid_token());
        }
        let idle = self.timeouts.get().await.idle_secs() as f64;
        let digest = tokens::token_digest(refresh_token);
        let race = |version| {
            self.sessions.take_replaced(Race {
                token_hash: &digest,
                user_agent: &agent,
                idle_secs: idle,
                version,
            })
        };
        match self.used(&digest, race).await? {
            Attempt::Done((access_token, ())) => Ok(Renewal::Raced(access_token)),
            _ => Err(ApiError::invalid_token()),
        }
    }
}
