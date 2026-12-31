//! A query parameter with one value is given once (issue #1520, OWASP ASVS 5.0.0 V15.3.7): a program in front of Headla that reads the
//! first of two values and a route that reads the last would see two different requests. A list may be repeated: its values add up.

use super::query::bracket_path;
use super::told;
use crate::error::{ApiError, ApiResult};

/// The parameters whose value is a list; `aggregate` is one in brackets too (`aggregate[sum]`).
const LISTS: [&str; 7] = [
    "sort",
    "sort[]",
    "fields",
    "fields[]",
    "count",
    "aggregate",
    "rights",
];

/// Refuse the query (decoded pairs) when a parameter with one value is given more than once, whatever its values are, or when a filter
/// in brackets would replace another one because its path is the beginning of the other (`filter[a]` and `filter[a][_eq]`). A filter
/// with too many brackets is refused as well (issue #1581).
pub fn refuse_repeated(pairs: &[(String, String)]) -> ApiResult<()> {
    let singles = pairs.iter().map(|(name, _)| name).filter(|n| !is_list(n));
    let mut read: Vec<(Vec<String>, &String)> = singles
        .map(|n| Ok((read_as(n)?, n)))
        .collect::<ApiResult<_>>()?;
    // In this order a path stands directly before those it begins, and the first of two equal ones stays first.
    read.sort_by(|a, b| a.0.cmp(&b.0));
    for two in read.windows(2) {
        let [(first, one), (second, other)] = two else {
            continue;
        };
        if first == second {
            return Err(ApiError::invalid_query(format!(
                "\"{other}\" may be given only once.",
                other = told(other)
            )));
        }
        if second.starts_with(first) {
            return Err(ApiError::invalid_query(format!(
                "\"{one}\" and \"{other}\" cannot be used together.",
                one = told(one),
                other = told(other)
            )));
        }
    }
    Ok(())
}

fn is_list(name: &str) -> bool {
    LISTS.contains(&name) || name.starts_with("aggregate[")
}

/// What the readers take a name for: a filter in brackets is its path, so `filter[a][_eq` is `filter[a][_eq]`; any other name is itself.
/// The JSON form (`filter`) is no beginning of those paths: both forms may be used together.
fn read_as(name: &str) -> ApiResult<Vec<String>> {
    Ok(match bracket_path(name, "filter")? {
        Some(path) if !path.is_empty() => {
            std::iter::once("filter[".to_string()).chain(path).collect()
        }
        _ => vec![name.to_string()],
    })
}

#[cfg(test)]
#[path = "repeated_tests.rs"]
mod tests;
