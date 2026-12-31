//! How long a refused client waits before it tries again.

use super::ApiError;

/// The seconds after which a client may ask again for what is not available right now.
const UNAVAILABLE_SECS: u64 = 5;

/// What is said when two changes of the same items waited for each other and the database ended this one, which has changed nothing.
pub const UNDONE_BY_ANOTHER: &str =
    "Another request changed the same items at the same time, so nothing was saved. Send the request again.";

impl ApiError {
    /// Whether the same request can succeed later as it is: nothing refused it, the database or the server only had no time or place for it now.
    pub fn passes(&self) -> bool {
        self.status() == 503 || *self == ApiError::conflict(UNDONE_BY_ANOTHER)
    }

    /// Seconds to wait before trying again (the `Retry-After` header), when the error asks for it.
    pub fn retry_after(&self) -> Option<u64> {
        match self {
            ApiError::Unseen { shown, .. } => shown.retry_after(),
            ApiError::TooManyAttempts(secs) | ApiError::Busy(secs) => Some((*secs).max(1)),
            ApiError::Unavailable(_) | ApiError::TooManyOpenRequests => Some(UNAVAILABLE_SECS),
            _ => None,
        }
    }
}
