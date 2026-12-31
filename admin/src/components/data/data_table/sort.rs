//! Sorting by clicking a column header: ascending, descending, off. The sort
//! is sent to the API as the `sort` parameter (`title`, `-title`).

/// The column sorted by and whether it is descending.
pub type Sort = Option<(String, bool)>;

/// The sort after a click on `key`'s header.
pub fn next(current: &Sort, key: &str) -> Sort {
    match current {
        Some((k, false)) if k == key => Some((key.to_string(), true)),
        Some((k, true)) if k == key => None,
        _ => Some((key.to_string(), false)),
    }
}

/// The sort the heading menu asks for: `key` in the direction named.
pub fn set(key: &str, descending: bool) -> Sort {
    Some((key.to_string(), descending))
}

/// The API's `sort` parameter for a sort (None = leave it out).
pub fn param(sort: &Sort) -> Option<String> {
    sort.as_ref()
        .map(|(k, desc)| format!("{}{k}", if *desc { "-" } else { "" }))
}

/// The `aria-sort` value of a column header.
pub fn aria(sort: &Sort, key: &str) -> &'static str {
    match sort {
        Some((k, false)) if k == key => "ascending",
        Some((k, true)) if k == key => "descending",
        _ => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(k: &str, desc: bool) -> Sort {
        Some((k.to_string(), desc))
    }

    #[test]
    fn clicks_cycle_ascending_descending_off() {
        let s = next(&None, "title");
        assert_eq!(s, some("title", false));
        let s = next(&s, "title");
        assert_eq!(s, some("title", true));
        let s = next(&s, "title");
        assert_eq!(s, None);
        assert_eq!(next(&s, "title"), some("title", false));
    }

    /// The heading menu names a direction, so a second press of the same line keeps it (a click on the heading cycles, the menu does not).
    #[test]
    fn the_menu_sets_a_direction_and_keeps_it() {
        assert_eq!(set("views", true), some("views", true));
        assert_eq!(set("views", false), some("views", false));
    }

    #[test]
    fn another_column_starts_ascending() {
        assert_eq!(next(&some("title", true), "views"), some("views", false));
        assert_eq!(next(&some("title", false), "views"), some("views", false));
    }

    #[test]
    fn the_api_parameter_and_aria_value() {
        assert_eq!(param(&None), None);
        assert_eq!(param(&some("views", false)).as_deref(), Some("views"));
        assert_eq!(param(&some("views", true)).as_deref(), Some("-views"));
        assert_eq!(aria(&some("views", true), "views"), "descending");
        assert_eq!(aria(&some("views", false), "views"), "ascending");
        assert_eq!(aria(&some("views", false), "title"), "none");
        assert_eq!(aria(&None, "title"), "none");
    }
}
