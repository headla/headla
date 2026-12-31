//! The variables of the server itself: the server secret, the log format and filter and the development switch.

use super::var;

/// The three variables that name the server secret: `HEADLA_SECRET`, `HEADLA_SECRET_PREVIOUS` (the keys it
/// replaced) and `HEADLA_KEYRING_FILE`.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct SecretVars {
    pub secret: Option<String>,
    pub previous: Option<String>,
    pub keyring_file: Option<String>,
}

impl std::fmt::Debug for SecretVars {
    /// Which of them are set, and the name of the file; never a secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let hidden = |secret: &Option<String>| secret.as_ref().map(|_| "[redacted]");
        f.debug_struct("SecretVars")
            .field("secret", &hidden(&self.secret))
            .field("previous", &hidden(&self.previous))
            .field("keyring_file", &self.keyring_file)
            .finish()
    }
}

/// The variables of the server secret.
pub fn secret_vars(secret: impl Fn(&str) -> Option<String>) -> SecretVars {
    SecretVars {
        secret: secret("HEADLA_SECRET"),
        previous: secret("HEADLA_SECRET_PREVIOUS"),
        keyring_file: var("HEADLA_KEYRING_FILE"),
    }
}

/// `HEADLA_LOG_FORMAT`, as written.
pub fn log_format() -> Option<String> {
    var("HEADLA_LOG_FORMAT")
}

/// `RUST_LOG`, as written: what the server log holds.
pub fn log_filter() -> Option<String> {
    var("RUST_LOG")
}

/// Is `HEADLA_DEV=1` set (the switch that lets `headla db reset` run)?
pub fn dev_mode() -> bool {
    var("HEADLA_DEV").as_deref() == Some("1")
}
