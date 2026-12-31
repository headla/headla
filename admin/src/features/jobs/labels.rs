//! The labels of the states of a background job. The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    ("queued", key!("components-status-queued"), "", "clock"),
    ("running", key!("components-status-running"), "blue", "play"),
    ("done", key!("common-done"), "green", "check"),
    (
        "failed",
        key!("components-status-failed"),
        "red",
        "circle-x",
    ),
    ("cancelled", key!("common-cancelled"), "orange", "x"),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
