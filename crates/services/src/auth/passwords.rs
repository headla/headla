//! Argon2id password hashing, off the async threads.
//!
//! The cost is set here and not left to the library's default: 19 MiB of memory, 2 passes,
//! 1 lane, the second minimum configuration of the OWASP Password Storage Cheat Sheet
//! ("Argon2id": m=19456, t=2, p=1). A test keeps it at or above those minimums.
//!
//! Only a few are hashed at once, however many requests ask for it (OWASP ASVS 5.0.0 V15.2.2, issue #1492): the others wait
//! for their turn, and a request that waits too long for its turns, all of them together, is told that the server is busy (#1607).

use argon2::{Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version};
use headla_core::*;
use std::cell::Cell;
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

/// Memory in KiB (19 MiB).
pub const MEMORY_KIB: u32 = 19_456;
/// Passes over the memory.
pub const PASSES: u32 = 2;
/// Lanes (degree of parallelism).
pub const LANES: u32 = 1;

/// How long the passwords and codes of one request wait for their turns, all together.
pub(crate) const LONGEST_WAIT: Duration = Duration::from_secs(10);

tokio::task_local! {
    /// How long the running request may still wait for turns (`shared/request.rs` sets it). Outside a request each hash has
    /// [`LONGEST_WAIT`] of its own.
    pub(crate) static WAIT_LEFT: Cell<Duration>;
}

/// The hasher: Argon2id, version 0x13, with the cost above.
fn argon2() -> Argon2<'static> {
    let params = Params::new(MEMORY_KIB, PASSES, LANES, None).unwrap_or_default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

/// The most passwords hashed at once, however many cores the machine has.
const MOST_AT_ONCE: usize = 8;

/// How many passwords are hashed at once on a machine with this many `cores`: one for each core, and never more than eight
/// (152 MiB).
fn at_once(cores: usize) -> usize {
    cores.clamp(1, MOST_AT_ONCE)
}

/// The turns of the whole server: every hash and every check holds one while it runs (issue #1492).
static TURNS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Arc::new(Semaphore::new(at_once(cores)))
});

#[cfg(test)]
tokio::task_local! {
    /// The turns of one test, so a test that takes them all does not stop the others.
    static OWN_TURNS: Arc<Semaphore>;
}

/// Do costly `work` on a blocking thread, in a turn of the server.
async fn in_turn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    // Without a turn every test that hashes a password would wait 10 seconds for each: fail at once instead.
    #[cfg(test)]
    assert_ne!(at_once(1), 0, "no password is ever hashed");
    #[cfg(test)]
    if let Ok(own) = OWN_TURNS.try_with(Arc::clone) {
        return in_turn_of(&own, work).await;
    }
    in_turn_of(&TURNS, work).await
}

/// One of `turns`, when it comes before the request has waited [`LONGEST_WAIT`] in all; else the server is busy.
async fn next_turn(turns: &Arc<Semaphore>) -> ApiResult<OwnedSemaphorePermit> {
    let left = WAIT_LEFT.try_with(Cell::get).unwrap_or(LONGEST_WAIT);
    let asked = Instant::now();
    let turn = tokio::time::timeout(left, turns.clone().acquire_owned()).await;
    // Outside a request there is nothing to take the wait from.
    let _ = WAIT_LEFT.try_with(|left| left.set(left.get().saturating_sub(asked.elapsed())));
    let Ok(turn) = turn else {
        tracing::warn!("a password was not hashed: every turn stayed taken");
        return Err(ApiError::Busy(LONGEST_WAIT.as_secs()));
    };
    turn.map_err(|e| ApiError::internal(e.to_string()))
}

/// Do costly `work` in one of `turns` ([`next_turn`]). The work holds the turn, not the request: the work of a request that is
/// given up goes on, and so does its turn.
async fn in_turn_of<T: Send + 'static>(
    turns: &Arc<Semaphore>,
    work: impl FnOnce() -> T + Send + 'static,
) -> ApiResult<T> {
    let turn = next_turn(turns).await?;
    let work = move || {
        let _turn = turn;
        work()
    };
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
}

/// Hash a password with Argon2id (the cost above, a random salt), when its turn comes.
pub async fn hash_password(password: &str) -> ApiResult<String> {
    let pw = password.to_string();
    in_turn(move || argon2().hash_password(pw.as_bytes()).map(|h| h.to_string()))
        .await?
        .map_err(|e| ApiError::internal(format!("password hashing failed: {e}")))
}

/// Check a password against a stored Argon2 hash, when its turn comes (the comparison is constant-time). An error is no
/// answer about the password, so it never counts as a wrong one.
pub async fn verify_password(password: &str, hash: &str) -> ApiResult<bool> {
    let (pw, hash) = (password.to_string(), hash.to_string());
    in_turn(move || match PasswordHash::new(&hash) {
        Ok(parsed) => argon2().verify_password(pw.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    })
    .await
}

/// Was this stored hash made with less memory or fewer passes than a hash of today, or with another algorithm or version of it? Then the
/// next sign-in renews it (issue #1506). The lanes only split the same work, so they do not count.
pub fn is_outdated(hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return true;
    };
    let Ok(cost) = Params::try_from(&parsed) else {
        return true;
    };
    parsed.algorithm.as_str() != Algorithm::Argon2id.as_str()
        || parsed.version != Some(Version::V0x13.into())
        || cost.m_cost() < MEMORY_KIB
        || cost.t_cost() < PASSES
}

/// A real hash to check against when the email is unknown, so timing doesn't reveal accounts.
pub fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| {
        argon2()
            .hash_password(random_token().as_bytes())
            .map(|h| h.to_string())
            .unwrap_or_default()
    })
}

#[cfg(test)]
#[path = "password_turns_tests.rs"]
mod turns_tests;
#[cfg(test)]
#[path = "password_wait_tests.rs"]
mod wait_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_verify() {
        let h = hash_password("correct horse").await.unwrap_or_default();
        assert!(h.starts_with("$argon2id$"));
        assert_eq!(verify_password("correct horse", &h).await, Ok(true));
        assert_eq!(verify_password("wrong", &h).await, Ok(false));
        assert_eq!(verify_password("x", "not a hash").await, Ok(false));
        assert_eq!(verify_password("x", dummy_hash()).await, Ok(false));
    }

    /// The minimum configurations of the OWASP Password Storage Cheat Sheet for Argon2id:
    /// (memory in KiB, passes, lanes). Any one of them is enough.
    const OWASP_MINIMUMS: [(u32, u32, u32); 5] = [
        (47_104, 1, 1),
        (19_456, 2, 1),
        (12_288, 3, 1),
        (9_216, 4, 1),
        (7_168, 5, 1),
    ];

    /// The cost written in a PHC string: (memory, passes, lanes).
    fn cost_of(phc: &str) -> Option<(u32, u32, u32)> {
        let parsed = PasswordHash::new(phc).ok()?;
        let p = Params::try_from(&parsed).ok()?;
        Some((p.m_cost(), p.t_cost(), p.p_cost()))
    }

    #[tokio::test]
    async fn the_stored_hash_is_argon2id_with_at_least_the_owasp_minimum_cost() {
        let phc = hash_password("a password of some length")
            .await
            .unwrap_or_default();
        let parsed = PasswordHash::new(&phc).ok();
        let id = parsed.as_ref().map(|p| p.algorithm.as_str().to_string());
        assert_eq!(id.as_deref(), Some("argon2id"), "{phc}");
        assert_eq!(parsed.and_then(|p| p.version), Some(0x13), "version 1.3");
        let (m, t, p) = cost_of(&phc).unwrap_or((0, 0, 0));
        let ok = OWASP_MINIMUMS
            .iter()
            .any(|&(min_m, min_t, min_p)| m >= min_m && t >= min_t && p >= min_p);
        assert!(ok, "m={m} t={t} p={p} is below every OWASP minimum");
        assert!(!phc.contains("a password of some length"));
    }

    #[test]
    fn the_constants_are_one_of_the_owasp_minimum_configurations() {
        assert!(OWASP_MINIMUMS.contains(&(MEMORY_KIB, PASSES, LANES)));
    }

    #[tokio::test]
    async fn the_dummy_hash_costs_the_same_as_a_real_one() {
        let real = hash_password("anything").await.unwrap_or_default();
        assert_eq!(cost_of(dummy_hash()), cost_of(&real));
    }

    #[tokio::test]
    async fn each_hash_has_its_own_random_salt() {
        let a = hash_password("same password").await.unwrap_or_default();
        let b = hash_password("same password").await.unwrap_or_default();
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn a_password_is_checked_exactly_as_received() {
        let h = hash_password("  Spaced And Cased  ")
            .await
            .unwrap_or_default();
        assert_eq!(verify_password("  Spaced And Cased  ", &h).await, Ok(true));
        assert_eq!(
            verify_password("Spaced And Cased", &h).await,
            Ok(false),
            "no trimming"
        );
        assert_eq!(
            verify_password("  spaced and cased  ", &h).await,
            Ok(false),
            "no case change"
        );
        let long = "x".repeat(128);
        let h = hash_password(&long).await.unwrap_or_default();
        assert_eq!(verify_password(&long, &h).await, Ok(true));
        assert_eq!(
            verify_password(&long[..127], &h).await,
            Ok(false),
            "no truncation"
        );
    }
}
