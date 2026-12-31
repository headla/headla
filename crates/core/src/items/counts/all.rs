//! `count=all`: every item of the collection the caller may read.

crate::registry_entry! {
    /// The count.
    All: "all", order 10
}

impl super::CountSpec for All {
    fn meaning(&self) -> &'static str {
        "every item the caller may read"
    }
}
