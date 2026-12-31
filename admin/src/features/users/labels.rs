//! The labels of the states of a person's account. The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    (
        "active",
        key!("components-status-active"),
        "green",
        "circle-check",
    ),
    ("invited", key!("components-status-invited"), "blue", "mail"),
    (
        "suspended",
        key!("components-status-suspended"),
        "orange",
        "circle-pause",
    ),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
