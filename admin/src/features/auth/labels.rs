//! The labels of the states of an API token that are its own (`active` is the account state of the users feature). The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    (
        "expired",
        key!("components-status-expired"),
        "orange",
        "timer-off",
    ),
    ("revoked", key!("components-status-revoked"), "red", "ban"),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
