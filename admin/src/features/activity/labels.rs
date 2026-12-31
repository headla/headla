//! The labels of the actions of the activity list ("create", "login_failed"): one readable label, colour and icon for each action the server writes. The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    (
        "password_added",
        key!("components-status-password-added"),
        "violet",
        "key-round",
    ),
    (
        "identity_linked",
        key!("components-status-identity-linked"),
        "violet",
        "link",
    ),
    (
        "identity_unlinked",
        key!("components-status-identity-unlinked"),
        "orange",
        "unlink",
    ),
    (
        "identity_signed_up",
        key!("components-status-identity-signed-up"),
        "green",
        "user-plus",
    ),
    (
        "account_locked",
        key!("components-status-account-locked"),
        "red",
        "lock",
    ),
    (
        "account_unlocked",
        key!("components-status-account-unlocked"),
        "green",
        "lock-open",
    ),
    ("locked", key!("components-status-locked"), "red", "lock"),
    ("create", key!("common-created"), "green", "plus"),
    (
        "update",
        key!("components-status-updated"),
        "orange",
        "pencil",
    ),
    (
        "rename",
        key!("components-status-renamed"),
        "blue",
        "arrow-right-left",
    ),
    ("delete", key!("common-deleted"), "red", "trash"),
    (
        "login",
        key!("components-status-signed-in"),
        "green",
        "log-in",
    ),
    (
        "login_failed",
        key!("components-status-sign-in-failed"),
        "red",
        "shield-x",
    ),
    (
        "logout",
        key!("components-status-signed-out"),
        "",
        "log-out",
    ),
    (
        "invite",
        key!("components-status-invited"),
        "blue",
        "user-plus",
    ),
    (
        "invite_accepted",
        key!("components-status-invite-accepted"),
        "green",
        "user-check",
    ),
    (
        "password_changed",
        key!("components-status-password-changed"),
        "violet",
        "key-round",
    ),
    (
        "password_reset_requested",
        key!("components-status-reset-requested"),
        "blue",
        "mail",
    ),
    (
        "password_reset",
        key!("components-status-password-reset"),
        "violet",
        "key-round",
    ),
    (
        "email_change_requested",
        key!("components-status-email-requested"),
        "blue",
        "mail",
    ),
    (
        "email_changed",
        key!("components-status-email-changed"),
        "violet",
        "mail-check",
    ),
    ("two_factor_enabled", "2FA on", "green", "shield-check"),
    ("two_factor_disabled", "2FA off", "orange", "shield-off"),
    (
        "two_factor_codes_renewed",
        "2FA codes renewed",
        "violet",
        "refresh-cw",
    ),
    ("two_factor_reset", "2FA reset", "orange", "shield-off"),
    (
        "secret_rotated",
        key!("components-status-secret-rotated"),
        "violet",
        "key-round",
    ),
    (
        "session_ended",
        key!("components-status-session-ended"),
        "",
        "log-out",
    ),
    (
        "sessions_ended",
        key!("components-status-sessions-ended"),
        "",
        "log-out",
    ),
    ("revoke", key!("components-status-revoked"), "red", "ban"),
    ("cancel", key!("common-cancelled"), "orange", "x"),
    (
        "retry",
        key!("components-status-retried"),
        "orange",
        "rotate-ccw",
    ),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
