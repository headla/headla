//! Sorting lists by the API's `sort` parameter (`title,-views`): parse it
//! against the columns a list allows, and sort rows held in memory by it.
//! Item lists are sorted by the database (see `headla-db`); this serves the
//! smaller lists (users, roles) and the admin's lists that are already loaded.

use super::told;
use crate::error::{ApiError, ApiResult};
use std::cmp::Ordering;

/// One value of a row, comparable with the same kind of value in other rows.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub enum SortKey {
    /// Missing values sort first when ascending, like the database lists.
    Null,
    Bool(bool),
    Num(f64),
    /// Text compares without regard to case.
    Text(String),
}

impl SortKey {
    pub fn text(s: &str) -> SortKey {
        SortKey::Text(s.to_lowercase())
    }

    /// Text, or `Null` for a missing or empty value.
    pub fn opt_text(s: Option<&str>) -> SortKey {
        match s {
            Some(s) if !s.is_empty() => SortKey::text(s),
            _ => SortKey::Null,
        }
    }
}

/// `(column, descending)` pairs from `sort=a,-b`. A column that isn't in
/// `allowed` is a 400 INVALID_QUERY_PARAMETER.
pub fn parse_sort(sort: &[String], allowed: &[&str]) -> ApiResult<Vec<(String, bool)>> {
    sort.iter()
        .map(|s| {
            let (key, desc) = match s.strip_prefix('-') {
                Some(k) => (k, true),
                None => (s.as_str(), false),
            };
            if allowed.contains(&key) {
                Ok((key.to_string(), desc))
            } else {
                Err(ApiError::invalid_query(format!(
                    "Can't sort by \"{key}\"; use one of: {}.",
                    allowed.join(", "),
                    key = told(key)
                )))
            }
        })
        .collect()
}

/// Sort `rows` by `sort` (first key first). The sort is stable, so rows that
/// are equal keep their order. `key` reads one column of a row.
pub fn sort_by_keys<T>(
    rows: &mut [T],
    sort: &[String],
    allowed: &[&str],
    key: impl Fn(&T, &str) -> SortKey,
) -> ApiResult<()> {
    let keys = parse_sort(sort, allowed)?;
    rows.sort_by(|a, b| {
        for (k, desc) in &keys {
            let ord = key(a, k).partial_cmp(&key(b, k)).unwrap_or(Ordering::Equal);
            let ord = if *desc { ord.reverse() } else { ord };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        Ordering::Equal
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct P(&'static str, Option<f64>, bool);

    fn key(p: &P, k: &str) -> SortKey {
        match k {
            "name" => SortKey::text(p.0),
            "age" => p.1.map(SortKey::Num).unwrap_or(SortKey::Null),
            _ => SortKey::Bool(p.2),
        }
    }

    fn names(rows: &[P]) -> Vec<&str> {
        rows.iter().map(|p| p.0).collect()
    }

    fn sort(s: &str) -> Vec<String> {
        s.split(',').map(String::from).collect()
    }

    fn people() -> Vec<P> {
        vec![
            P("bob", Some(30.0), true),
            P("Ann", None, false),
            P("cy", Some(5.0), true),
            P("al", Some(30.0), false),
        ]
    }

    const ALLOWED: [&str; 3] = ["name", "age", "live"];

    #[test]
    fn sorts_ascending_descending_and_by_several_keys() {
        let mut rows = people();
        sort_by_keys(&mut rows, &sort("name"), &ALLOWED, key).unwrap();
        assert_eq!(names(&rows), ["al", "Ann", "bob", "cy"], "case-insensitive");
        sort_by_keys(&mut rows, &sort("-name"), &ALLOWED, key).unwrap();
        assert_eq!(names(&rows), ["cy", "bob", "Ann", "al"]);
        sort_by_keys(&mut rows, &sort("age"), &ALLOWED, key).unwrap();
        assert_eq!(names(&rows)[0], "Ann", "missing values first");
        sort_by_keys(&mut rows, &sort("-age,name"), &ALLOWED, key).unwrap();
        assert_eq!(names(&rows), ["al", "bob", "cy", "Ann"]);
        sort_by_keys(&mut rows, &sort("live,-name"), &ALLOWED, key).unwrap();
        assert_eq!(names(&rows), ["Ann", "al", "cy", "bob"]);
    }

    #[test]
    fn no_sort_keeps_the_order_and_unknown_columns_are_refused() {
        let mut rows = people();
        sort_by_keys(&mut rows, &[], &ALLOWED, key).unwrap();
        assert_eq!(names(&rows), ["bob", "Ann", "cy", "al"]);
        let bad = sort_by_keys(&mut rows, &sort("password"), &ALLOWED, key);
        assert!(matches!(bad, Err(ApiError::InvalidQuery(m)) if m.contains("password")));
        assert!(parse_sort(&sort("-"), &ALLOWED).is_err());
        assert_eq!(
            parse_sort(&sort("-age,name"), &ALLOWED).ok(),
            Some(vec![("age".to_string(), true), ("name".to_string(), false)])
        );
    }

    #[test]
    fn empty_text_counts_as_missing() {
        assert_eq!(SortKey::opt_text(Some("")), SortKey::Null);
        assert_eq!(SortKey::opt_text(None), SortKey::Null);
        assert_eq!(SortKey::opt_text(Some("Ab")), SortKey::text("aB"));
        assert!(SortKey::Null < SortKey::text("a"));
    }
}
