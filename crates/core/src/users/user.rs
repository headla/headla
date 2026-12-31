//! Users, refresh sessions and the activity log: their types and the rules for statuses.
//! The password policy is in [`crate::auth::password_policy`], the email rules in `headla_mail`.

use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Access token lifetime (15 minutes).
pub const ACCESS_TOKEN_TTL_MS: i64 = 15 * 60 * 1000;

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct User {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    /// Argon2id PHC string. Never sent to clients.
    #[serde(default, skip_serializing)]
    pub password_hash: String,
    pub status: String,
    #[serde(default)]
    pub last_access: Option<String>,
    /// The time zone the person chose (issue #109; none: the project's default, else the browser's), shown on their profile.
    #[serde(default)]
    pub time_zone: Option<String>,
    /// Raised when the password changes or the account is suspended; an access token
    /// made with an older version is refused.
    #[serde(default, skip_serializing)]
    pub token_version: i64,
    /// The TOTP secret, encrypted (never sent to clients).
    #[serde(default, skip_serializing)]
    pub totp_secret_enc: Option<String>,
    /// Two-factor sign-in is on.
    #[serde(default, skip_serializing)]
    pub totp_enabled: bool,
    /// The newest 30-second step of a code already used (a code works once).
    #[serde(default, skip_serializing)]
    pub totp_last_step: i64,
    /// The person proved they own the address (an invite or an email change they confirmed, or a provider that said so).
    #[serde(default, skip_serializing)]
    pub email_verified: bool,
    /// Failed sign-ins since the last lock or the last successful sign-in (the account lock counts them).
    #[serde(default, skip_serializing)]
    pub failed_sign_ins: i64,
    /// When the account lock ends, in Unix seconds (0: not locked). See `auth::account_lock`.
    #[serde(default, skip_serializing)]
    pub locked_until: i64,
}

/// The refusal (409) of an invite that is sent again to someone whose account is no longer `invited`.
pub const INVITE_ACCEPTED: &str = "This person has already accepted their invite.";

impl User {
    /// Can the person sign in with a password? (An account made by a provider has none.)
    pub fn has_password(&self) -> bool {
        !self.password_hash.is_empty()
    }
}

impl std::fmt::Debug for User {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("User")
            .field("id", &self.id)
            .field("email", &self.email)
            .field("first_name", &self.first_name)
            .field("last_name", &self.last_name)
            .field("password_hash", &"[redacted]")
            .field("status", &self.status)
            .field("last_access", &self.last_access)
            .field("time_zone", &self.time_zone)
            .field("token_version", &self.token_version)
            .field("totp_secret_enc", &"[redacted]")
            .field("totp_enabled", &self.totp_enabled)
            .field("totp_last_step", &self.totp_last_step)
            .field("failed_sign_ins", &self.failed_sign_ins)
            .field("locked_until", &self.locked_until)
            .finish()
    }
}

/// A sign-in session: only the SHA-256 digest of its refresh token is stored. The `id`
/// stays the same when the token is renewed and is what the access token and the list of
/// sessions use.
#[derive(Clone, PartialEq, Default)]
pub struct Session {
    pub token_hash: String,
    pub id: String,
    pub user_id: String,
    /// Still within its lifetime.
    pub valid: bool,
    /// The browser's `User-Agent` when the session began.
    pub user_agent: String,
    pub ip_address: Option<String>,
    /// `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    pub created: String,
    pub last_active: String,
    /// When the session ends whatever it does (the absolute timeout), same format.
    pub absolute_until: String,
    /// Signed in with "Keep me signed in".
    pub persistent: bool,
    /// The person's token version the session was made with; a renewal refuses it once the person's version is another (#573).
    pub token_version: i64,
}

impl std::fmt::Debug for Session {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("token_hash", &"[redacted]")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("valid", &self.valid)
            .field("user_agent", &self.user_agent)
            .field("ip_address", &self.ip_address)
            .field("created", &self.created)
            .field("last_active", &self.last_active)
            .field("absolute_until", &self.absolute_until)
            .field("persistent", &self.persistent)
            .field("token_version", &self.token_version)
            .finish()
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Activity {
    pub id: i64,
    pub action: String,
    pub user: Option<String>,
    pub timestamp: String,
    pub collection: String,
    pub item: String,
    /// Client address of the change; None for Headla's own work.
    #[serde(default)]
    pub ip_address: Option<String>,
    /// The client (`User-Agent`) of the change; None for Headla's own work and for older entries.
    #[serde(default)]
    pub user_agent: Option<String>,
    /// The request that made the change (`x-request-id`).
    #[serde(default)]
    pub request_id: Option<String>,
    /// Changed fields of an item before the change (create: none).
    #[serde(default)]
    pub before: Option<Value>,
    /// The same fields after the change (delete: none).
    #[serde(default)]
    pub after: Option<Value>,
}

/// Columns the activity log can be sorted by (`user` is the person who made the change).
pub const ACTIVITY_SORT: [&str; 6] = ["id", "timestamp", "action", "collection", "item", "user"];
/// Columns the user list can be sorted by.
pub const USER_SORT: [&str; 5] = ["email", "first_name", "last_name", "status", "last_access"];

/// Is `s` a day as `YYYY-MM-DD` (a real calendar date)?
pub fn valid_day(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return false;
    };
    let num = |p: &str, len: usize| (p.len() == len).then(|| p.parse::<u32>().ok()).flatten();
    let (Some(y), Some(m), Some(d)) = (num(y, 4), num(m, 2), num(d, 2)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// Which entries of the activity log to read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivityQuery {
    /// Entries to return; -1 = as many as an answer holds (a longer list is refused).
    pub limit: i64,
    /// The most entries an answer holds.
    pub max_limit: crate::items::MaxLimit,
    pub offset: i64,
    /// `-timestamp,action`; empty = newest first.
    pub sort: Vec<String>,
    /// Only the changes of one (collection, item).
    pub item: Option<(String, String)>,
    /// Only this action (`create`, `update`, `delete`, `login`, …).
    pub action: Option<String>,
    /// Only changes made by this user (id).
    pub user: Option<String>,
    /// Only changes in this collection.
    pub collection: Option<String>,
    /// Only changes from this day on (`YYYY-MM-DD`, in `zone`).
    pub from: Option<String>,
    /// Only changes up to the end of this day (`YYYY-MM-DD`, in `zone`).
    pub to: Option<String>,
    /// The time zone `from` and `to` are days of (an IANA name such as `Europe/Berlin`; None: UTC), so a day picked in the admin is
    /// the day its lists show (review 2 of issue #109).
    pub zone: Option<String>,
    /// Only the changes of one role (id): the role itself, its grants and its row policies.
    pub role: Option<String>,
    /// Which entries of the role the caller may find by their values. Set by the activity service from what the caller may
    /// read, never from the request: the default finds neither.
    pub role_scope: RoleScope,
}

/// The entries of a role that are found by their before and after values, which the log hides from a caller who may not
/// read them (review of issue #423): finding them by those values would tell what the hidden values are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoleScope {
    /// The people given the role or taken out of it (`users` entries with the roles before and after).
    pub members: bool,
    /// The role's row policies, a deleted one too (`row_policies` entries, a deleted one by its `role_id`).
    pub row_policies: bool,
}

pub fn check_user_status(status: &str) -> ApiResult<()> {
    match status {
        "active" | "suspended" | "draft" | "invited" | "archived" => Ok(()),
        _ => Err(ApiError::invalid_payload("Unknown user status.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_real_calendar_dates() {
        assert!(valid_day("2026-11-25"));
        assert!(valid_day("2024-02-29"), "a leap day");
        assert!(!valid_day("2026-02-29"));
        assert!(!valid_day("2026-13-01"));
        assert!(!valid_day("2026-4-01"), "two digits for the month");
        assert!(!valid_day("26-04-01"));
        assert!(!valid_day("yesterday"));
        assert!(!valid_day("2026-04-31"));
    }

    #[test]
    fn statuses() {
        assert!(check_user_status("suspended").is_ok());
        assert!(check_user_status("banned").is_err());
    }
}
