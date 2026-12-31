//! The words for a field a request names and the collection does not have, one for each place that can name one. The database layer says them
//! for a field that is missing and the permission check for one the caller may not read, so the two answers cannot differ (issue #1377).

use super::told;
use crate::error::Said;

/// A key of a `filter` on the collection `coll`.
pub fn filter_key(field: &str, coll: &str) -> Said {
    let words = format!(
        "Invalid filter key \"{field}\" on \"{coll}\".",
        field = told(field)
    );
    Said::of_missing(field, words)
}

/// What stands in a `filter` in the place of an operator: also a field of a related item, on a field that is no relation.
pub fn filter_operator(op: &str) -> Said {
    let words = format!("Unknown filter operator \"{op}\".", op = told(op));
    Said::of_missing(op, words)
}

/// A key of `sort`, without its `-`.
pub fn sort_field(field: &str) -> Said {
    let words = format!(
        "Can't sort by unknown field \"{field}\".",
        field = told(field)
    );
    Said::of_missing(field, words)
}

/// A field of `aggregate`.
pub fn aggregate_field(field: &str) -> Said {
    let words = format!(
        "Can't aggregate unknown field \"{field}\".",
        field = told(field)
    );
    Said::of_missing(field, words)
}

/// A field of an item to write to the collection `coll`.
pub fn written_field(field: &str, coll: &str) -> Said {
    let words = format!(
        "Field \"{field}\" doesn't exist in collection \"{coll}\".",
        field = told(field)
    );
    Said::of_missing(field, words)
}

// No test of this crate reads these words; those of `headla-access` and `headla-db` compare answers made of them with each other.
#[cfg(test)]
#[test]
fn the_words_name_what_was_sent_and_where() {
    use crate::ApiError;
    let said = |key: &str| {
        [
            filter_key(key, "posts"),
            filter_operator(key),
            sort_field(key),
            aggregate_field(key),
            written_field(key, "posts"),
        ]
    };
    let expected = |key: &str| {
        [
            format!("Invalid filter key \"{key}\" on \"posts\"."),
            format!("Unknown filter operator \"{key}\"."),
            format!("Can't sort by unknown field \"{key}\"."),
            format!("Can't aggregate unknown field \"{key}\"."),
            format!("Field \"{key}\" doesn't exist in collection \"posts\"."),
        ]
    };
    // The words cut a long key, and the refusal keeps it whole for the log (issue #1705).
    let long = format!("{}.email", "k".repeat(100));
    let cut = format!("{}…", "k".repeat(64));
    for (key, shown) in [("author.nope", "author.nope"), (&long, &cut)] {
        assert_eq!(said(key).map(|s| s.to_string()), expected(shown));
        for words in said(key) {
            assert_eq!(String::from(words.clone()), words.to_string());
            let query = ApiError::invalid_query(words.clone());
            assert_eq!(query.missing_key(), Some(key));
            assert_eq!(ApiError::invalid_payload(words).missing_key(), Some(key));
        }
    }
    let long = "Value for field \"nope\" is too long.";
    let other = ApiError::invalid_query(long);
    assert_eq!(
        (other.to_string().as_str(), other.missing_key()),
        (long, None)
    );
    assert_eq!(ApiError::Forbidden.missing_key(), None);
}
