//! The label tables of the features: each feature that shows a status badge registers its own, once, when the admin starts. The badge
//! (`components/data/status.rs`) keeps none of them. A new feature with states of its own adds its line here.

use crate::features::{activity, auth, items, jobs, settings, users};

/// Register every feature's labels. Calling it again changes nothing.
pub fn register_all() {
    activity::register_labels();
    auth::register_labels();
    items::register_labels();
    jobs::register_labels();
    settings::register_labels();
    users::register_labels();
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
