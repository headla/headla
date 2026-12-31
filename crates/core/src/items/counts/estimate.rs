//! `count=estimate` (issue #525): about how many items the filter and the search find, from the database's statistics
//! and not from counting them, so it costs the same on a table of two million rows as on one of ten. `count=*` leaves it out.

crate::registry_entry! {
    /// The count.
    Estimate: "estimate", order 30
}

impl super::CountSpec for Estimate {
    fn meaning(&self) -> &'static str {
        "about how many items the filter and the search find, from the statistics"
    }

    fn in_star(&self) -> bool {
        false
    }
}
