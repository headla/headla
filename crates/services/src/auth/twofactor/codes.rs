//! Recovery codes: ten per person, each shown once. A code has 48 random bits, which is below
//! the 112 bits at which a plain hash would do, so it is stored with a password hashing
//! algorithm: Argon2id with a random salt, the same as passwords (OWASP ASVS 5.0.0 V6.5.2). A
//! code works once. Guesses are counted by the rate limit.

use crate::auth::{hash_password, verify_password};
use headla_core::{random_token, ApiResult};

/// How many codes a person gets.
pub const COUNT: usize = 10;

/// A code as a person types it: no spaces and dashes, lower case.
pub fn normalize(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_lowercase()
}

/// A new code, `abcd-ef01-2345` (48 random bits in hexadecimal).
fn code() -> String {
    let r = random_token();
    format!("{}-{}-{}", &r[0..4], &r[4..8], &r[8..12])
}

/// The Argon2id hash stored for `code` (the PHC string holds its random salt).
pub async fn hash(code: &str) -> ApiResult<String> {
    hash_password(&normalize(code)).await
}

/// Whether `typed` is the code behind `stored`.
pub async fn matches(stored: &str, typed: &str) -> ApiResult<bool> {
    verify_password(&normalize(typed), stored).await
}

/// A fresh set: the codes to show once, and the hashes to store.
pub async fn generate() -> ApiResult<(Vec<String>, Vec<String>)> {
    let mut shown = Vec::with_capacity(COUNT);
    let mut stored = Vec::with_capacity(COUNT);
    for _ in 0..COUNT {
        let c = code();
        stored.push(hash(&c).await?);
        shown.push(c);
    }
    Ok((shown, stored))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ten_different_codes_are_made_and_only_argon2id_hashes_are_kept() {
        let Ok((shown, stored)) = generate().await else {
            panic!("no codes")
        };
        assert_eq!((shown.len(), stored.len()), (COUNT, COUNT));
        let mut sorted = shown.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), COUNT, "all different");
        for (c, h) in shown.iter().zip(&stored) {
            assert_eq!(c.len(), 14, "{c}");
            assert!(h.starts_with("$argon2id$"), "{h}");
            assert!(!h.contains(c.as_str()) && !h.contains(&normalize(c)));
            assert_eq!(matches(h, c).await, Ok(true));
        }
    }

    #[tokio::test]
    async fn a_code_matches_however_it_is_typed_and_a_wrong_one_does_not() {
        let stored = hash("abcd-ef01-2345").await.unwrap_or_default();
        assert_eq!(matches(&stored, "ABCD-EF01-2345").await, Ok(true));
        assert_eq!(matches(&stored, "abcd ef01 2345").await, Ok(true));
        assert_eq!(matches(&stored, "abcdef012345").await, Ok(true));
        assert_eq!(matches(&stored, "abcd-ef01-2346").await, Ok(false));
        assert_eq!(matches(&stored, "").await, Ok(false));
    }

    #[tokio::test]
    async fn the_same_code_hashed_twice_has_two_salts() {
        let a = hash("abcd-ef01-2345").await.unwrap_or_default();
        let b = hash("abcd-ef01-2345").await.unwrap_or_default();
        assert_ne!(a, b);
    }
}
