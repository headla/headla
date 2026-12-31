//! The sign-in rate limit. Two parts work together (every address is counted by `address_key`, so an IPv6 client counts by
//! its /64 prefix, issue #750):
//!
//! * a flood guard per client address (`limiter_flood.rs`, in memory, per instance): sign-ins faster than a person can type are refused at once, which
//!   also caps the Argon2 work an attacker can make the server do;
//! * a failure counter per client address and per email with exponential
//!   backoff (the policy is in `headla_core::ratelimit`). The counters live in
//!   Redis, so every instance agrees; when Redis is down they live in memory.
//!
//! Emails are counted whether or not an account exists, so the answer never
//! tells which accounts there are. Nobody is locked out for good: a lock lasts
//! at most 15 minutes and failures are forgotten after an hour.
//!
//! The code of a provider sign-in that waits for its second factor (scope
//! `pending`, issue #628) has three keys: the address (`pending:ip:<address>`),
//! the ticket guard of the address (`pending:email:<digest of the address>`,
//! filled by unknown tickets, locked accounts and tickets whose person was
//! deleted) and the person
//! (`pending:email:<digest of the user id>`). A wrong code counts for the
//! address and the person; a right code clears only the person.
//!
//! The proofs a signed-in person gives (two-factor setup, turning it off and new
//! recovery codes in scope `2fa`, re-authentication in `reauth`, the current
//! password in `change`, issue #631) all go through [`Limiter::attempt`]: the
//! lock is checked first, a wrong answer counts for the address and the person
//! (`<scope>:email:<digest of the user id>`), and a right answer clears only the
//! person. The address keeps its count, so one known answer never buys an
//! attacker more guesses.
//!
//! Since issue #749 those proofs, the sign-in, the code of a waiting sign-in and
//! the renewal count each attempt before the secret is looked at
//! ([`Limiter::take`], `limiter_take.rs`), so a burst of requests gets no more
//! tries than the same requests one after another.

use crate::auth::tokens::token_digest;
use headla_cache::Cache;
use headla_core::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[path = "limiter_flood.rs"]
mod flood;
#[path = "limiter_memory.rs"]
mod memory;
#[path = "limiter_take.rs"]
mod take;
use flood::Flood;
use memory::{Memory, MEMORY_KEYS};
pub use take::{Counter, Taken};

/// Sign-in attempts one address may make per minute, whatever their outcome.
const FLOOD_PER_MINUTE: u32 = 60;

/// The scope of sign-in attempts (password resets and one-time links count apart).
pub const SIGN_IN: &str = "login";

/// What a proof found, for [`Limiter::attempt`]. A right answer may carry what the proof found out (the person it read, the
/// time step of a code), which `attempt` gives back.
#[derive(Debug)]
pub enum Verdict<T = ()> {
    /// The answer is right: the person's failures in the scope are cleared.
    Right(T),
    /// The answer is wrong: one failure for the address and the person, and this error goes back.
    Wrong(ApiError),
}

/// The text of the client address that counters use (`unknown` when the address is not known).
pub fn address(acc: &Caller) -> &str {
    acc.ip.as_deref().unwrap_or("unknown")
}

pub struct Limiter {
    cache: Arc<Cache>,
    flood: Flood,
    memory: Arc<Memory>,
}

crate::opaque_debug!(Limiter);

/// The counter name of an address in `scope`: `<scope>:` and [`address_key`], so an IPv6 client counts by its /64 (#750).
fn ip_name(scope: &str, ip: &str) -> String {
    format!("{scope}:{}", address_key(Some(ip)))
}

/// The counter name of an email: its digest, so no address is written to Redis.
fn email_name(scope: &str, email: &str) -> String {
    format!("{scope}:email:{}", token_digest(&email_key(email)))
}

impl Limiter {
    pub fn new(cache: Arc<Cache>) -> Limiter {
        Limiter::with_flood_limit(cache, FLOOD_PER_MINUTE)
    }

    /// A limiter that lets each address make `per_minute` attempts a minute.
    pub fn with_flood_limit(cache: Arc<Cache>, per_minute: u32) -> Limiter {
        Limiter {
            cache,
            flood: Flood::new(per_minute, governor::clock::DefaultClock::default()),
            memory: Arc::new(Memory::new(MEMORY_KEYS)),
        }
    }

    /// Refuse the attempt when the address is flooding or the address or the
    /// email is locked. The error says how long to wait.
    pub async fn check(&self, ip: &str, email: &str) -> ApiResult<()> {
        self.check_in(SIGN_IN, ip, email).await
    }

    /// The same for another kind of attempt (`scope`), which has its own counters.
    pub async fn check_in(&self, scope: &str, ip: &str, email: &str) -> ApiResult<()> {
        self.flood(ip)?;
        let (a, b) = (
            self.locked(&ip_name(scope, ip)).await,
            self.locked(&email_name(scope, email)).await,
        );
        Self::refuse(a.max(b))
    }

    /// Count a failed sign-in against the address and the email.
    pub async fn failed(&self, ip: &str, email: &str) {
        self.failed_in(SIGN_IN, ip, email).await;
    }

    /// Count an attempt of another kind (`scope`) against the address and the email.
    pub async fn failed_in(&self, scope: &str, ip: &str, email: &str) {
        self.count(&ip_name(scope, ip), PER_IP).await;
        self.count(&email_name(scope, email), PER_EMAIL).await;
    }

    /// Refuse when the address `ip` makes attempts faster than a person types (the flood guard, shared by every scope).
    pub fn flood(&self, ip: &str) -> ApiResult<()> {
        self.flood.check(ip).map_err(ApiError::TooManyAttempts)
    }

    /// Refuse while the address `ip` is locked in `scope`. No flood guard: it is keyed by address only and shared with
    /// sign-in, and this check is for requests a browser makes on every page load (issue #627).
    pub async fn check_address(&self, scope: &str, ip: &str) -> ApiResult<()> {
        Self::refuse(self.locked(&ip_name(scope, ip)).await)
    }

    /// Refuse while one person (`key`, such as a user id) is locked in `scope`. Only the person's key is read: no flood guard
    /// and no address, because `check_in` already counted and checked the request.
    pub async fn check_person(&self, scope: &str, key: &str) -> ApiResult<()> {
        Self::refuse(self.locked(&email_name(scope, key)).await)
    }

    /// `Ok` while free (0 seconds left), else the refusal that says how long to wait.
    fn refuse(secs: u64) -> ApiResult<()> {
        match secs {
            0 => Ok(()),
            secs => Err(ApiError::TooManyAttempts(secs)),
        }
    }

    /// Count a failure of `scope` against the address `ip` only, with the backoff `policy`.
    pub async fn failed_address(&self, scope: &str, ip: &str, policy: Backoff) {
        self.count(&ip_name(scope, ip), policy).await;
    }

    /// A successful sign-in clears the email's failures (the address keeps its own).
    pub async fn succeeded(&self, email: &str) {
        self.succeeded_in(SIGN_IN, email).await;
    }

    /// A success of another kind (`scope`) clears the failures of `key` (an email or a person) there, in both stores (issue
    /// #753); the address keeps its own.
    pub async fn succeeded_in(&self, scope: &str, key: &str) {
        self.forget(&email_name(scope, key)).await;
    }

    /// Self-test hook: forget the failures and the lock of the address `ip` in `scope` (issue #729), after a wrong try the
    /// self-test made on purpose, so the steps after it start from no count. Only the self-test and tests call it: the
    /// architecture rule `self_test_hooks_called_elsewhere` (issue #852) refuses a call anywhere else.
    pub async fn self_test_forget_address(&self, scope: &str, ip: &str) {
        self.forget(&ip_name(scope, ip)).await;
    }

    /// Self-test hook: forget the failures and lift the locks of the address `ip` and of `key` (an email or a person) in
    /// `scope` only, the lock the self-test reached on purpose (issue #733). Only the self-test and tests call it: the
    /// architecture rule `self_test_hooks_called_elsewhere` (issue #852) refuses a call anywhere else.
    pub async fn self_test_lift(&self, scope: &str, ip: &str, key: &str) {
        self.forget(&ip_name(scope, ip)).await;
        self.forget(&email_name(scope, key)).await;
    }

    /// Forget the counter and the lock of `name` in both stores, so memory failures from a Redis outage go (issue #753).
    async fn forget(&self, name: &str) {
        self.cache.forget(name).await;
        self.memory.forget(name);
    }

    /// Check a signed-in person's answer in `scope` and count it. The flood guard runs first, then one attempt is taken for the
    /// address and the person ([`Limiter::take_all`]: 429 when either is locked, and `proof` does not run). Then `proof` runs:
    /// `Wrong` keeps both attempts as failures and returns its error; `Right` gives back the address's, clears only the person
    /// (its attempt is disarmed, so nothing undoes a wrong answer counted after the clear, #831) and gives back what it carries; a fault (`Err`) gives both back, so it counts and clears nothing, and is returned as it
    /// is. Every database read of the proof belongs in `proof`, so a locked request costs no read (#752).
    pub async fn attempt<T>(
        &self,
        scope: &str,
        ip: &str,
        person: &str,
        proof: impl std::future::Future<Output = ApiResult<Verdict<T>>>,
    ) -> ApiResult<T> {
        self.flood(ip)?;
        let [address, who] = self
            .take_all([Counter::address(scope, ip), Counter::person(scope, person)])
            .await?;
        match proof.await {
            Ok(Verdict::Right(found)) => {
                self.give_back([address]).await;
                self.succeeded_in(scope, person).await;
                who.disarm();
                Ok(found)
            }
            Ok(Verdict::Wrong(e)) => {
                self.keep([address, who]).await;
                Err(e)
            }
            Err(fault) => {
                self.give_back([address, who]).await;
                Err(fault)
            }
        }
    }

    /// Seconds left on the lock of `name` (0 = free).
    async fn locked(&self, name: &str) -> u64 {
        if let Some(left) = self.cache.lock_left(name).await {
            return left;
        }
        self.memory.lock_left(name, Instant::now())
    }

    /// One more failure of `name`, and the lock it brings.
    async fn count(&self, name: &str, policy: Backoff) {
        if let Some(n) = self.cache.count_up(name, FAILURE_MEMORY_SECS).await {
            let lock = policy.lock_secs(u32::try_from(n).unwrap_or(u32::MAX));
            if lock > 0 {
                self.cache.lock_for(name, lock).await;
            }
            return;
        }
        let (now, hour) = (Instant::now(), Duration::from_secs(FAILURE_MEMORY_SECS));
        self.memory.with_counter(name, now, hour, |e| {
            e.failures = e.failures.saturating_add(1);
            e.last = now;
            e.lock_for(policy.lock_secs(e.failures), now);
        });
    }
}

#[cfg(test)]
#[path = "limiter_tests.rs"]
mod tests;
