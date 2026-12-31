//! Email addresses in a request: checked with the mail crate's parser (`lettre::Address`), so
//! what is stored can be sent to. A bad address is a `400` that names the field `email`.

use headla_core::{ApiError, ApiResult};

/// The address as it is stored (trimmed, lower case, valid) or a `400` for the field `email`.
/// See `headla_mail::normalize_email` for the rules and why the whole address is lower-cased.
pub fn normalize_email(email: &str) -> ApiResult<String> {
    headla_mail::normalize_email(email).map_err(|why| ApiError::field("email", why))
}
