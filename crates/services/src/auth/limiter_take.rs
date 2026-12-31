//! Taking an attempt (issue #749). [`Limiter::take`] counts one attempt on a counter and checks it against the limit in
//! one step, before the secret is looked at, so requests sent at the same moment can never all pass a lock that none of them
//! has counted yet. A taken attempt stays counted, as a failure, unless it is given back ([`Limiter::give_back`]): a right
//! answer, a fault or an answer that is no guess gives it back, so only wrong answers keep their count. A taken attempt that
//! is dropped (the client went away during the look-up, and the handler was dropped with it) is given back too: only
//! [`Limiter::keep`] makes an attempt a failure (review of issue #749).
//!
//! The counter lets through its free number of attempts and no more: the attempt that reaches the free number locks the
//! counter when it is taken, for the backoff of the failure after it ([`Backoff::lock_secs`]), so the next one is refused
//! until the lock ends, and each later kept failure doubles the lock. A refused attempt counts nothing. Giving back an attempt
//! that set the lock also lifts the lock.
//!
//! Failures are forgotten [`FAILURE_MEMORY_SECS`] after the last kept one: taking an attempt does not make the earlier
//! failures last longer, only [`Limiter::keep`] does (review of issue #749: right answers from a busy shared address must not
//! keep old failures alive).

use super::memory::Memory;
use super::{email_name, ip_name, Limiter, SIGN_IN};
use headla_cache::Cache;
use headla_core::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A counter of one kind of attempt, with its backoff: an address or a person in a scope.
#[derive(Debug, Clone)]
pub struct Counter {
    name: String,
    policy: Backoff,
    /// Seconds a failure is remembered after the last kept one.
    memory_secs: u64,
}

impl Counter {
    /// The counter of the client address `ip` in `scope`, with the backoff of an address.
    pub fn address(scope: &str, ip: &str) -> Counter {
        Counter {
            name: ip_name(scope, ip),
            policy: PER_IP,
            memory_secs: FAILURE_MEMORY_SECS,
        }
    }

    /// The counter of a person (`key`: an email or a user id, kept as a digest) in `scope`, with the backoff of an email.
    pub fn person(scope: &str, key: &str) -> Counter {
        Counter {
            name: email_name(scope, key),
            policy: PER_EMAIL,
            memory_secs: FAILURE_MEMORY_SECS,
        }
    }

    /// The same counter with another backoff.
    pub fn with_policy(self, policy: Backoff) -> Counter {
        Counter { policy, ..self }
    }

    /// The same counter, remembering failures for `secs` seconds instead of [`FAILURE_MEMORY_SECS`].
    pub fn with_memory(self, secs: u64) -> Counter {
        Counter {
            memory_secs: secs.max(1),
            ..self
        }
    }

    /// The locks of the attempts from the free number on: the backoff of the failure after each, up to the longest lock.
    fn ladder(&self) -> Vec<u64> {
        let p = self.policy;
        let mut steps = Vec::new();
        for failures in p.free.saturating_add(1)..=p.free.saturating_add(33) {
            let secs = p.lock_secs(failures);
            steps.push(secs);
            if secs >= p.max_secs {
                break;
            }
        }
        steps
    }
}

/// One attempt [`Limiter::take`] counted. [`Limiter::keep`] keeps it as a failure and renews the failure memory;
/// [`Limiter::give_back`] takes it back; [`Taken::disarm`] leaves it as it is. Dropped, it is given back: in memory at once,
/// on Redis by a task of its own. A give-back changes nothing once its counter has started again (its failure memory ran out,
/// or a right answer cleared it): the attempt belongs to the counter's earlier epoch (issue #831).
#[derive(Debug)]
#[must_use = "a taken attempt is given back when dropped; keep it to count a failure"]
pub struct Taken {
    name: String,
    memory_secs: u64,
    /// The epoch of the counter the attempt was counted in.
    epoch: u64,
    /// This attempt set the lock of the counter.
    locked: bool,
    /// It was counted in memory, because Redis was not there.
    memory: bool,
    /// The stores it was counted in, until it is kept or given back.
    open: Option<Stores>,
}

/// The stores of a limiter, held by an attempt that is not kept or given back yet.
struct Stores {
    cache: Arc<Cache>,
    memory: Arc<Memory>,
}

impl std::fmt::Debug for Stores {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stores")
    }
}

impl Taken {
    /// Leave the attempt as it is, without touching the stores: it is neither kept nor given back, and dropping it does
    /// nothing. For an attempt whose counter a right answer has just cleared (issue #831): a give-back after the clear would
    /// otherwise land on whatever the counter holds by then.
    pub fn disarm(mut self) {
        self.open = None;
    }
}

impl Drop for Taken {
    /// An attempt neither kept, given back nor disarmed is given back.
    fn drop(&mut self) {
        let Some(stores) = self.open.take() else {
            return;
        };
        let (name, epoch, locked) = (std::mem::take(&mut self.name), self.epoch, self.locked);
        match tokio::runtime::Handle::try_current() {
            Ok(rt) if !self.memory => {
                rt.spawn(async move {
                    let (cache, memory) = (&stores.cache, &stores.memory);
                    give_back_one((cache, memory), &name, (epoch, locked), false).await
                });
            }
            _ => stores.memory.give_back(&name, epoch, locked),
        }
    }
}

/// Count one less on the counter `name` in the epoch `epoch` (in memory when `in_memory`, or when Redis is not there) and
/// lift its lock when `locked`.
async fn give_back_one(
    (cache, memory): (&Cache, &Memory),
    name: &str,
    (epoch, locked): (u64, bool),
    in_memory: bool,
) {
    if !in_memory && cache.count_down(name, epoch, locked).await.is_some() {
        return;
    }
    memory.give_back(name, epoch, locked);
}

impl Limiter {
    /// Count one attempt on `counter` and check it, in one step: "too many attempts" (and nothing counted) while the counter
    /// is locked or another attempt past the free number is running.
    pub async fn take(&self, counter: &Counter) -> ApiResult<Taken> {
        match self.take_in_cache(counter).await {
            Some(answer) => answer,
            None => self.take_in_memory(counter),
        }
    }

    /// [`Limiter::take`] on every counter in order; when one refuses, those already taken are given back.
    pub async fn take_all<const N: usize>(&self, counters: [Counter; N]) -> ApiResult<[Taken; N]> {
        let mut held = Vec::with_capacity(N);
        for counter in &counters {
            match self.take(counter).await {
                Ok(taken) => held.push(taken),
                Err(e) => {
                    self.give_back(held).await;
                    return Err(e);
                }
            }
        }
        held.try_into().map_err(|_| {
            ApiError::Internal("the taken attempts do not match their counters".into())
        })
    }

    /// Take back attempts that are no failure: each counts one less, and one that set its counter's lock lifts it.
    pub async fn give_back(&self, taken: impl IntoIterator<Item = Taken>) {
        for mut t in taken {
            if t.open.take().is_some() {
                let stores = (&*self.cache, &*self.memory);
                give_back_one(stores, &t.name, (t.epoch, t.locked), t.memory).await;
            }
        }
    }

    /// Keep attempts as failures: the failures of each counter are remembered from now on.
    pub async fn keep(&self, taken: impl IntoIterator<Item = Taken>) {
        for mut t in taken {
            t.open = None;
            if !t.memory && self.cache.renew(&t.name, t.memory_secs).await.is_some() {
                continue;
            }
            self.memory.renew(&t.name, Instant::now());
        }
    }

    /// One sign-in failure for the address `ip` and the email (or person) `email` where no attempt was taken before the proof
    /// (the provider callback, issue #831): an attempt is taken and kept at once on each counter, so these failures lock at
    /// the same count as wrong passwords on the same counters. A counter that is locked counts nothing.
    pub async fn count_failure(&self, ip: &str, email: &str) {
        for counter in [
            Counter::address(SIGN_IN, ip),
            Counter::person(SIGN_IN, email),
        ] {
            if let Ok(taken) = self.take(&counter).await {
                self.keep([taken]).await;
            }
        }
    }

    /// "Too many attempts" while `counter` is locked; nothing is counted. Only for a request that looks no secret up, so it
    /// is refused like every request from a locked address but never takes an attempt (issue #831).
    pub async fn refuse_while_locked(&self, counter: &Counter) -> ApiResult<()> {
        Self::refuse(self.locked(&counter.name).await)
    }

    /// The take on Redis; None when Redis is not there.
    async fn take_in_cache(&self, c: &Counter) -> Option<ApiResult<Taken>> {
        let answer = self
            .cache
            .count_attempt(&c.name, c.memory_secs, c.policy.free, &c.ladder())
            .await?;
        Some(match answer {
            Ok(counted) => Ok(Taken {
                name: c.name.clone(),
                memory_secs: c.memory_secs,
                epoch: counted.epoch,
                locked: counted.lock > 0,
                memory: false,
                open: Some(self.stores()),
            }),
            Err(left) => Err(ApiError::TooManyAttempts(left)),
        })
    }

    /// The take in memory, under its lock.
    fn take_in_memory(&self, c: &Counter) -> ApiResult<Taken> {
        let (now, memory) = (Instant::now(), Duration::from_secs(c.memory_secs));
        let (epoch, locked) = self.memory.with_counter(&c.name, now, memory, |e| {
            Self::refuse(e.lock_left(now))?;
            if e.failures == 0 {
                e.last = now;
            }
            e.failures = e.failures.saturating_add(1);
            let lock = c.policy.lock_secs(e.failures.saturating_add(1));
            e.lock_for(lock, now);
            ApiResult::Ok((e.epoch, lock > 0))
        })?;
        Ok(Taken {
            name: c.name.clone(),
            memory_secs: c.memory_secs,
            epoch,
            locked,
            memory: true,
            open: Some(self.stores()),
        })
    }

    fn stores(&self) -> Stores {
        Stores {
            cache: self.cache.clone(),
            memory: self.memory.clone(),
        }
    }
}
