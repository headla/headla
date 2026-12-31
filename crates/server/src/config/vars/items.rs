//! The variables of the items: how many versions of each are kept, and how many of them one answer holds.

use super::var;

/// `HEADLA_REVISIONS_KEEP`, as written: how many versions of each item are kept.
pub fn revisions_keep() -> Option<String> {
    var("HEADLA_REVISIONS_KEEP")
}

/// `HEADLA_MAX_LIMIT`, as written: the most items one answer holds (issue #1490).
pub fn max_limit() -> Option<String> {
    var("HEADLA_MAX_LIMIT")
}
