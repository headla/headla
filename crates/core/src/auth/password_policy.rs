//! The one password policy, for every way a password is set: the first-run setup, an account made
//! by an administrator, a person's own change, a reset link and an invite link. Pure code; the
//! services decide which length applies and whether the optional breached-password check runs.
//!
//! * **Length** (NIST SP 800-63B-4 section 3.1.1.2; OWASP ASVS 5.0.0 V6.2.1): an account without
//!   two-factor sign-in needs at least [`DEFAULT_MIN_WITHOUT_TWO_FACTOR`] (15) characters, the
//!   project may ask for more; an account with it needs [`MIN_WITH_TWO_FACTOR`] (12), never fewer
//!   than [`MIN_ABSOLUTE`] (8). At most [`MAX_PASSWORD_LEN`] (128), counted in characters.
//! * **No composition rules** (NIST: "SHALL NOT impose other composition rules"; ASVS V6.2.5):
//!   nothing about letters, digits or symbols.
//! * **Blocklist** (NIST: "known commonly used, expected, or compromised passwords"; ASVS V6.1.2,
//!   V6.2.11): the context-specific words of [`context_words`] (also with digits, years and
//!   symbols around them), the common passwords of [`crate::auth::common_passwords`] and runs and
//!   repeats of characters.

use super::common_passwords::{is_common, is_patterned};
use crate::error::{ApiError, ApiResult};

/// Shortest password of an account that has two-factor sign-in (or whose role requires it).
pub const MIN_WITH_TWO_FACTOR: usize = 12;
/// The floor under every length: NIST allows passwords used with a second factor to be shorter,
/// but never under eight.
pub const MIN_ABSOLUTE: usize = 8;
/// Shortest password of an account without two-factor sign-in, and the default (and lowest value)
/// of the project's setting.
pub const DEFAULT_MIN_WITHOUT_TWO_FACTOR: usize = 15;
/// Longest password accepted anywhere (Argon2 work grows with the length).
pub const MAX_PASSWORD_LEN: usize = 128;
/// The name of the product, always one of the context words.
pub const PRODUCT_NAME: &str = "headla";

/// What the password may not be built from: the facts about the service and the person.
#[derive(Debug, Clone, Copy, Default)]
pub struct PolicyContext<'a> {
    pub project_name: &'a str,
    pub email: &'a str,
    pub first_name: &'a str,
    pub last_name: &'a str,
}

/// How long a password has to be: `setting_min` (the project's `password_min_length`) for an
/// account without two-factor sign-in, [`MIN_WITH_TWO_FACTOR`] for one with it; never under
/// [`MIN_ABSOLUTE`].
pub fn required_length(setting_min: usize, two_factor: bool) -> usize {
    let wanted = if two_factor {
        MIN_WITH_TWO_FACTOR
    } else {
        setting_min.max(DEFAULT_MIN_WITHOUT_TWO_FACTOR)
    };
    wanted.max(MIN_ABSOLUTE)
}

/// The letters of a text in lower case, nothing else: `Corner Shop 2026!` and `corner-shop` are
/// both `cornershop`, so digits, years, spaces and symbols around or between the words of a
/// context word do not make a password different.
fn letters(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The words a password may not be (only their letters count, in any case): the
/// project name, the product name, the email address and its local part (and the pieces of the
/// local part), the first and last name and both together.
pub fn context_words(ctx: &PolicyContext) -> Vec<String> {
    let local = ctx.email.trim().split('@').next().unwrap_or("");
    let mut words = vec![
        ctx.project_name.to_string(),
        PRODUCT_NAME.to_string(),
        ctx.email.trim().to_string(),
        local.to_string(),
        ctx.first_name.to_string(),
        ctx.last_name.to_string(),
        format!("{}{}", ctx.first_name, ctx.last_name),
        format!("{}{}", ctx.last_name, ctx.first_name),
    ];
    words.extend(local.split(['.', '_', '-', '+']).map(String::from));
    let mut out: Vec<String> = words
        .iter()
        .map(|w| letters(w))
        .filter(|w| w.chars().count() >= 3)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Is the password one of the context words, alone or with digits, years or symbols around or
/// between them? (The whole password is compared, not a part of it: NIST SP 800-63B-4.)
pub fn is_context_specific(password: &str, ctx: &PolicyContext) -> bool {
    let key = letters(password);
    !key.is_empty() && context_words(ctx).contains(&key)
}

/// The policy: `required` is [`required_length`]. A refusal is a 400 problem that names the field
/// `password` and says why, so the person can choose another.
pub fn check_password(password: &str, required: usize, ctx: &PolicyContext) -> ApiResult<()> {
    let len = password.chars().count();
    let problem = if len < required {
        Some(format!("Passwords need at least {required} characters."))
    } else if len > MAX_PASSWORD_LEN {
        Some(format!("Use at most {MAX_PASSWORD_LEN} characters."))
    } else if is_context_specific(password, ctx) {
        Some(
            "This password is made of the project name, the product name, your email address or \
             your name. Choose another."
                .to_string(),
        )
    } else if is_common(password) {
        Some("This password is too common. Choose a longer or less predictable one.".to_string())
    } else if is_patterned(password) {
        Some("This password is too predictable (a repeat or a run of characters).".to_string())
    } else {
        None
    };
    match problem {
        Some(m) => Err(ApiError::field("password", m)),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "password_policy_tests.rs"]
mod tests;
