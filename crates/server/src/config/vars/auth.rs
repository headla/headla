//! The variables of signing in: the breach-check service of the passwords.

use super::garbled;
use super::var;

/// `HEADLA_PWNED_URL`: the address of the breach-check service; the public service when it is not set or blank. A value that is not text
/// is given as it can be shown, so the check of the address refuses it.
pub fn pwned_url() -> String {
    own_pwned_url().unwrap_or_else(|| crate::pwned::DEFAULT_URL.into())
}

/// The address that `HEADLA_PWNED_URL` names, when it is set and not blank.
pub fn own_pwned_url() -> Option<String> {
    let given = var("HEADLA_PWNED_URL").unwrap_or_else(|| garbled("HEADLA_PWNED_URL"));
    Some(given.trim().to_string()).filter(|url| !url.is_empty())
}
