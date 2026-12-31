//! The labels of the health marks of the server page. The badge (`components/data/status.rs`) holds
//! none of them: the feature registers this table when the admin starts (`app/labels.rs`).

use crate::components::{register_labels, Entry};
use crate::i18n::key;

/// Code, label, colour, icon.
pub const LABELS: &[Entry] = &[
    ("ok", "OK", "green", "check"),
    ("down", key!("components-status-down"), "red", "circle-x"),
];

/// Tell the badge these labels.
pub fn register() {
    register_labels(LABELS);
}
