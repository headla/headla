//! The labels of the states of content. The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    (
        "published",
        key!("common-published"),
        "green",
        "circle-check",
    ),
    ("draft", key!("common-draft"), "", "file-pen"),
    ("archived", key!("common-archived"), "orange", "archive"),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
