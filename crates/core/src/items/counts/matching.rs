//! `count=matching`: the items the filter and the search find.

crate::registry_entry! {
    /// The count.
    Matching: "matching", order 20
}

impl super::CountSpec for Matching {
    fn meaning(&self) -> &'static str {
        "the items the filter and the search find"
    }
}
