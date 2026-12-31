//! One-time links by email: an invite and a password reset. A secret is 244 random
//! bits, shown only in the email; only its SHA-256 digest is stored. It works once
//! and before it expires (an invite 60 minutes, a reset 10), and a newer link for the
//! same person and purpose replaces the older one. A new password or a new address of the person ends their
//! open invite and reset links (issue #1294).

use crate::auth::token_digest;
use headla_core::{random_token, ApiResult, Audit, NewLink};
use headla_db::{Consumed, OneTimeRepository, Purpose};
use std::sync::Arc;

/// The limit that counts the tries with a link of every kind (a wrong or used secret is a failed try).
pub const LINK: &str = "link";

/// Minutes a reset link works: it is an out-of-band authentication request, which OWASP ASVS
/// 5.0.0 V6.5.5 limits to 10 minutes.
pub const RESET_MINUTES: u64 = 10;
/// Minutes an invite link works: an invite is an activation code (ASVS V6.4.1), not an
/// authentication request, so it lasts long enough for a person to get to it.
pub const INVITE_MINUTES: u64 = 60;

/// Minutes the confirmation link of a new email address works. Like the invite it asks the
/// owner of an address to confirm, it is not an authentication request, and the person who asked
/// has re-authenticated already (password, and a code when two-factor sign-in is on).
pub const EMAIL_CHANGE_MINUTES: u64 = 60;

/// Minutes a ticket of a provider sign-in works (to re-authenticate, or to give the code of the second factor): a short window, like
/// an authentication request (ASVS V6.5.5).
pub const PROVIDER_TICKET_MINUTES: u64 = 5;

/// Minutes a link of this purpose works.
pub fn minutes(purpose: Purpose) -> u64 {
    match purpose {
        Purpose::Reset => RESET_MINUTES,
        Purpose::Invite => INVITE_MINUTES,
        Purpose::EmailChange => EMAIL_CHANGE_MINUTES,
        Purpose::Fresh | Purpose::Pending => PROVIDER_TICKET_MINUTES,
    }
}

/// The address of a one-time link: the page `page` of the admin at `public_url`, with the secret after the `#`. A browser never sends that
/// part to a server, so the secret cannot stand in the log of a proxy (ASVS V14.2.1, issue #1501). Every link of an email is made here.
pub fn link_to(public_url: &str, page: &str, secret: &str) -> String {
    format!(
        "{}/admin/{page}#token={secret}",
        public_url.trim_end_matches('/')
    )
}

#[derive(Clone)]
pub struct OneTime {
    repo: Arc<dyn OneTimeRepository>,
}

impl OneTime {
    pub fn new(repo: Arc<dyn OneTimeRepository>) -> OneTime {
        OneTime { repo }
    }

    /// A new link secret for `user_id`, stored on its own (no change goes with it): the digest is
    /// stored and the secret returned (the only time it exists in clear). Services use [`draft`]
    /// so the link is stored with the change it belongs to; this is for the tests of the rules.
    #[cfg(test)]
    pub async fn issue(&self, user_id: &str, purpose: Purpose) -> ApiResult<String> {
        let secret = random_token();
        let ttl = minutes(purpose) * 60;
        self.repo
            .issue(&token_digest(&secret), user_id, purpose, ttl)
            .await?;
        Ok(secret)
    }

    /// A new link for `user_id` that is stored with the change `audit` describes, in the same
    /// transaction (the transactional outbox pattern): nothing is stored until the repository
    /// commits `audit`, and a change that is rolled back leaves no link. Returns the secret.
    pub fn draft(
        &self,
        user_id: &str,
        (purpose, payload): (Purpose, &str),
        audit: &mut Audit,
    ) -> String {
        let secret = random_token();
        audit.store_link(NewLink {
            token_hash: token_digest(&secret),
            user_id: user_id.into(),
            purpose: purpose.as_str().into(),
            ttl_secs: minutes(purpose) * 60,
            payload: payload.into(),
        });
        secret
    }

    /// A ticket for `user_id` with what it applies (`payload`), stored on its own: the secret is returned (the only time it exists in
    /// clear) and only its digest is kept. For the tickets of a provider sign-in (`Fresh`, `Pending`), which change nothing.
    pub async fn ticket(
        &self,
        user_id: &str,
        purpose: Purpose,
        payload: &str,
    ) -> ApiResult<String> {
        let secret = random_token();
        let ttl = minutes(purpose) * 60;
        self.repo
            .issue_with((&token_digest(&secret), user_id, purpose), ttl, payload)
            .await?;
        Ok(secret)
    }

    /// Look at a link without using it up, once the limit of tries with a link (`LINK`) lets address `ip` try; none when it
    /// is not a link `wanted` takes.
    pub async fn peek_limited(
        &self,
        (limiter, ip): (&crate::auth::Limiter, &str),
        secret: &str,
        wanted: impl Fn(Purpose) -> bool,
    ) -> ApiResult<Option<Consumed>> {
        limiter.check_in(LINK, ip, ip).await?;
        Ok(self.peek(secret).await?.filter(|l| wanted(l.purpose)))
    }

    /// Look at a link without using it up.
    pub async fn peek(&self, secret: &str) -> ApiResult<Option<Consumed>> {
        self.repo.peek(&token_digest(secret.trim())).await
    }

    /// Use a link up, with its payload.
    pub async fn consume_full(&self, secret: &str) -> ApiResult<Option<Consumed>> {
        self.repo.consume_full(&token_digest(secret.trim())).await
    }

    /// Use a link up: (person, purpose) when the secret is known, unused and fresh.
    pub async fn consume(&self, secret: &str) -> ApiResult<Option<(String, Purpose)>> {
        self.repo.consume(&token_digest(secret.trim())).await
    }
}

#[cfg(test)]
#[path = "onetime_tests.rs"]
mod tests;
