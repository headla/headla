//! Sessions and tokens: handing out an access and a refresh token (renewing them is in `renewal.rs`), replacing
//! the refresh token after a re-authentication, signing out, and turning a bearer token into
//! a caller. The timeouts (idle and absolute) are enforced here and in the session repository.

use super::network::check_address;
use super::tokens::{self, Subject, Verified};
use super::{AuthService, Origin};
use crate::shared::crud::CrudService;
use crate::users::account_of;
use headla_access::{escapes_limits, Access};
use headla_core::*;
use headla_db::NewSession;

/// The tokens handed out at sign-in and refresh.
pub struct Tokens {
    pub access_token: String,
    /// Lifetime of the access token in milliseconds.
    pub expires: i64,
    pub refresh_token: String,
    /// Seconds the refresh token works (the idle timeout, or less near the absolute end).
    pub refresh_secs: i64,
    /// The session was made with "Keep me signed in".
    pub persistent: bool,
}

impl std::fmt::Debug for Tokens {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("access_token", &"[redacted]")
            .field("expires", &self.expires)
            .field("refresh_token", &"[redacted]")
            .field("refresh_secs", &"[redacted]")
            .field("persistent", &self.persistent)
            .finish()
    }
}

/// A new refresh token for a session that stays (after a re-authentication).
pub struct Rotation {
    pub refresh_token: String,
    pub refresh_secs: i64,
    pub persistent: bool,
}

impl std::fmt::Debug for Rotation {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rotation")
            .field("refresh_token", &"[redacted]")
            .field("refresh_secs", &"[redacted]")
            .field("persistent", &self.persistent)
            .finish()
    }
}

/// What a new session is made from at sign-in.
pub(super) struct Seed {
    id: String,
    user_agent: String,
    ip: Option<String>,
    persistent: bool,
}

impl Seed {
    /// A new session for a sign-in from `from`.
    pub(super) fn new(from: &Origin, persistent: bool) -> Seed {
        Seed {
            id: headla_core::items::system_id(),
            user_agent: kept_agent(from.user_agent.as_deref().unwrap_or("")),
            ip: from.ip.clone(),
            persistent,
        }
    }
}

impl AuthService {
    /// A signed access token for `user` in `session`, made with the current token version.
    pub(super) async fn access_token_for(&self, user: &User, session: &str) -> ApiResult<String> {
        let a = self.access().await?;
        let roles = a.caller_for(&user.id).roles;
        let who = Subject {
            user: &user.id,
            roles,
            session,
            version: user.token_version,
            audience: &self.audience,
        };
        tokens::sign_with(&self.keys, who, tokens::now())
    }

    pub(super) async fn issue(&self, user: &User, seed: Seed) -> ApiResult<Tokens> {
        let access_token = self.access_token_for(user, &seed.id).await?;
        let refresh_token = random_token();
        let hash = tokens::token_digest(&refresh_token);
        let timeouts = self.timeouts.get().await;
        let refresh_secs = self
            .sessions
            .insert(NewSession {
                id: &seed.id,
                token_hash: &hash,
                user_id: &user.id,
                ttl_secs: timeouts.idle_secs() as f64,
                absolute_secs: timeouts.absolute_secs(seed.persistent) as f64,
                absolute_until: None,
                persistent: seed.persistent,
                user_agent: &seed.user_agent,
                ip_address: seed.ip.as_deref(),
                created: None,
                token_version: user.token_version,
            })
            .await?;
        Ok(Tokens {
            access_token,
            expires: ACCESS_TOKEN_TTL_MS,
            refresh_token,
            refresh_secs: refresh_secs as i64,
            persistent: seed.persistent,
        })
    }

    /// Replace the refresh token of the caller's session by a new one; the old one stops
    /// working at once (OWASP ASVS 5.0.0 V7.2.4: a new session token on re-authentication).
    pub async fn rotate_session(&self, acc: &Caller) -> ApiResult<Rotation> {
        self.rotate_to(acc, None).await
    }

    /// As [`AuthService::rotate_session`]; with `version` (the value a raise returned), the session carries that token version from
    /// now on (#573), and is renewed only when its own version was exactly one lower: else it is refused as an ended session (#741).
    pub(super) async fn rotate_to(
        &self,
        acc: &Caller,
        version: Option<i64>,
    ) -> ApiResult<Rotation> {
        let session = acc.session.as_deref().ok_or_else(ApiError::forbidden)?;
        let refresh_token = random_token();
        let idle = self.timeouts.get().await.idle_secs() as f64;
        let hash = tokens::token_digest(&refresh_token);
        let rotated = self
            .sessions
            .rotate(session, &hash, idle, version)
            .await?
            .ok_or_else(ApiError::invalid_token)?;
        Ok(Rotation {
            refresh_token,
            refresh_secs: rotated.secs as i64,
            persistent: rotated.persistent,
        })
    }

    /// Sign out by a refresh token: its session is removed; `invalid_token` when no session has it.
    pub async fn logout(&self, refresh_token: &str) -> ApiResult<()> {
        self.signed_out(refresh_token).await.answer
    }

    /// Turn a bearer token (JWT access token or API token, or none) into a caller.
    /// Roles are read fresh from the snapshot, so changes apply at once. A caller whose role may not be used from `ip` is refused
    /// (see `network.rs`); one without a token has no role of their own, so no list applies.
    pub async fn authenticate(&self, token: Option<&str>, ip: Option<String>) -> ApiResult<Caller> {
        let Some(token) = token.filter(|t| !t.is_empty()) else {
            return Ok(Caller {
                ip,
                ..Caller::anon()
            });
        };
        if looks_like_token(token) {
            return self.api_token_caller(token, ip).await;
        }
        let who = tokens::verify_with(&self.keys, token, &self.audience)?;
        self.user_caller(who, ip).await
    }

    /// Could `token` be somebody's? It is an access token this server signed and that has not run out, or has the form of an API token,
    /// which only a look-up in the database tells apart from a guess.
    pub fn may_be_somebody(&self, token: Option<&str>) -> bool {
        token.is_some_and(|t| {
            looks_like_token(t) || tokens::verify_with(&self.keys, t, &self.audience).is_ok()
        })
    }

    /// The counters a request is counted against for the general rate limit (see
    /// [`crate::ApiLimiter`]): a valid access token counts for its person; an API token counts
    /// for the address and for itself (a digest, never the secret), because a token is
    /// only known to be real after a database look-up; everything else counts for the address.
    /// The address comes first: once it is over the limit, no made-up token gets a counter (issue #1864).
    pub fn rate_keys(&self, token: Option<&str>, ip: Option<&str>) -> Vec<String> {
        let address = address_key(ip);
        match token.filter(|t| !t.is_empty()) {
            Some(t) if looks_like_token(t) => {
                vec![address, format!("token:{}", tokens::token_digest(t))]
            }
            Some(t) => match tokens::verify_with(&self.keys, t, &self.audience) {
                Ok(who) => vec![format!("user:{}", who.user)],
                Err(_) => vec![address],
            },
            None => vec![address],
        }
    }

    /// The caller behind an access token, if the user is active, the token is of their
    /// current version and its session is still alive (not signed out, not idle too long,
    /// not past its absolute end).
    async fn user_caller(&self, who: Verified, ip: Option<String>) -> ApiResult<Caller> {
        let user = account_of(&*self.users, &who.user)
            .await?
            .filter(|u| u.status == "active" && u.token_version == who.version)
            .ok_or_else(ApiError::invalid_token)?;
        let a = self.access().await?;
        let mut caller = a.caller_for(&user.id);
        caller.ip = ip;
        // Before the session is touched: a refused request does not keep it alive (issue #1255).
        check_address(&a, &caller)?;
        let idle = self.timeouts.get().await.idle_secs() as f64;
        if !self.sessions.touch(&who.session, idle).await? {
            return Err(ApiError::invalid_token());
        }
        caller.two_factor_pending = !user.totp_enabled && a.requires_two_factor(&caller.roles);
        caller.session = Some(who.session);
        Ok(caller)
    }

    /// A token works only while the person who made it is still there, active, and holds the token's role (or is a superuser), the
    /// rule its making followed; else its writes would be recorded under a person who no longer exists or holds it (issue #803). No
    /// other role of theirs may have a limit that the token's role lacks, or the token would do what they may not (issue #1854).
    async fn maker_still_holds(&self, a: &Access, maker: &str, role: &str) -> ApiResult<()> {
        let active = account_of(&*self.users, maker)
            .await?
            .is_some_and(|u| u.status == "active");
        let held = a.caller_for(maker);
        let own = held.roles.as_slice();
        let bound = || own.iter().any(|r| r == role) && !escapes_limits(a, own, role);
        if active && (held.superuser || bound()) {
            Ok(())
        } else {
            Err(ApiError::invalid_token())
        }
    }

    /// The caller behind an API token: only its role (no user), so its requests
    /// run under the grants and row policies of that role and of the roles it is based on (issue #1128). Its writes are recorded under the person who made it (issue #742), who must still hold its role (issue #803).
    async fn api_token_caller(&self, secret: &str, ip: Option<String>) -> ApiResult<Caller> {
        let digest = tokens::token_digest(secret);
        let stored = self
            .api_tokens
            .by_hash(&digest)
            .await?
            .filter(|s| constant_time_eq(s.hash.as_bytes(), digest.as_bytes()))
            .ok_or_else(ApiError::invalid_token)?;
        match stored.token.status.as_str() {
            "active" => {}
            "expired" => return Err(ApiError::token_expired()),
            _ => return Err(ApiError::invalid_token()),
        }
        let a = self.access().await?;
        let role = stored.token.role.clone();
        a.role(&role).ok_or_else(ApiError::invalid_token)?;
        if let Some(maker) = &stored.person {
            self.maker_still_holds(&a, maker, &role).await?;
        }
        let caller = Caller {
            user: None,
            superuser: a.any_superuser(std::slice::from_ref(&role)),
            held: a.held(std::slice::from_ref(&role)),
            roles: vec![role],
            ip,
            request: None,
            token: Some(stored.token.id.clone()),
            token_person: stored.person,
            session: None,
            two_factor_pending: false,
            agent: None,
        };
        // Before the use is recorded: a refused call is no use of the token (issue #1255).
        check_address(&a, &caller)?;
        if let Err(e) = self.api_tokens.touch(&stored.token.id).await {
            tracing::warn!(error = %e, "could not record the use of an API token");
        }
        Ok(caller)
    }
}
