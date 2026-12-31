//! How much one query may ask for (issue #1861; OWASP ASVS 5.0.0 V15.2.2): every condition, sort field and aggregate is work for PostgreSQL,
//! and everybody may send the queries of a visitor. What asks for more is refused with the reason, never cut. The filter of a row policy
//! is counted the same way ([`check_policy_filter`]), because it runs with every query on its collection.

use super::query::Query;
use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The most conditions of a filter, those of all its groups and relations together.
pub const MOST_CONDITIONS: usize = 200;
/// The most fields in `sort`.
pub const MOST_SORTS: usize = 20;
/// The most figures in `aggregate`.
pub const MOST_AGGREGATES: usize = 20;
/// The most names in `fields`.
pub const MOST_FIELDS: usize = 200;
/// The most words in `search`, of which the first few terms are looked for ([`super::search::MOST_TERMS`]).
pub const MOST_WORDS: usize = 100;

/// How many conditions `filter` holds: one for each operator, wherever it stands, and one for a field or a relation without any, which is
/// work too. A group counts what is in it.
pub fn conditions(filter: &Value) -> usize {
    let Value::Object(parts) = filter else {
        return 1;
    };
    let count = |(key, value): (&String, &Value)| match (key.as_str(), value) {
        ("_and" | "_or", Value::Array(group)) => group.iter().map(conditions).sum(),
        (operator, _) if operator.starts_with('_') => 1,
        (_, of_a_field) => conditions(of_a_field).max(1),
    };
    parts.iter().map(count).sum()
}

fn at_most(found: usize, most: usize, refusal: impl Fn() -> String) -> ApiResult<()> {
    if found > most {
        return Err(ApiError::invalid_query(refusal()));
    }
    Ok(())
}

/// Refuse a search of more than [`MOST_WORDS`] words.
pub fn check_words(search: &str) -> ApiResult<()> {
    at_most(search.split_whitespace().count(), MOST_WORDS, || {
        format!("\"search\" may have at most {MOST_WORDS} words.")
    })
}

/// Refuse a query that asks for more than one may.
pub(super) fn check(q: &Query) -> ApiResult<()> {
    let filter = q.filter.as_ref().map_or(0, conditions);
    at_most(filter, MOST_CONDITIONS, || {
        format!(
            "\"filter\" may hold at most {MOST_CONDITIONS} conditions together; it has {filter}."
        )
    })?;
    at_most(q.sort.len(), MOST_SORTS, || {
        format!("\"sort\" may name at most {MOST_SORTS} fields.")
    })?;
    at_most(q.aggregate.len(), MOST_AGGREGATES, || {
        format!("\"aggregate\" may ask for at most {MOST_AGGREGATES} figures.")
    })?;
    at_most(q.fields.len(), MOST_FIELDS, || {
        format!("\"fields\" may name at most {MOST_FIELDS} fields.")
    })?;
    check_words(q.search.as_deref().unwrap_or_default())
}

/// Refuse the `filter` of a row policy (its `part`, `using` or `check`) with more conditions than a query may hold.
pub fn check_policy_filter(part: &str, filter: &Value) -> ApiResult<()> {
    if conditions(filter) > MOST_CONDITIONS {
        return Err(ApiError::invalid_payload(format!(
            "\"{part}\" of a row policy may hold at most {MOST_CONDITIONS} conditions together. Split it into several row policies."
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "query_size_tests.rs"]
mod tests;
