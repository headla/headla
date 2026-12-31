//! Which links a search goes through (issue #1772): for each word, those whose related items have it in their title at all. An `EXISTS` over the
//! related table is a part of the search that no index answers, and then PostgreSQL reads the whole table, so it is left out for a word that no
//! related title holds.
//!
//! The question itself can read the whole related table: PostgreSQL may not use the trigram index of a title behind a row policy with a condition
//! (`ILIKE` is not leakproof). So it is asked only when many rows are searched; for a few, each looks up its own related item by key, which is
//! faster (issue #1777: 0.3 ms instead of 640 ms for 50 rows that link to 1,000,000 items). The same holds for the few rows that a filter
//! leaves of a large collection, but only when PostgreSQL finds them for less than the questions cost (issue #1831): the link in the search
//! keeps the index of the searched text from being used, so a filter without an index would read the whole searched table, which a cheap
//! question avoids. The questions run in the transaction of the read, so the row policies of the related collections decide for the caller.

use super::counts::estimate::{explain, plan_of, plan_rows};
use crate::db_err;
use crate::query::{any_titled, goes_through, SearchedLink};
use headla_core::items::search::{self, Through};
use headla_core::{ApiResult, Collection};
use sea_query::{Condition, PostgresQueryBuilder, Query};
use sea_query_sqlx::{SqlxBinder, SqlxValues};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, Row};

/// From this many rows on, PostgreSQL is asked first which words the related titles hold. Fewer rows look up their related items by key
/// ([`SearchedLink::by_key`]): 1.5 ms for 1,000 rows and 8 ms for 4,999 that link to 1,000,000 items behind a policy (issue #1831).
const MANY_ROWS: i64 = 5_000;

/// Which of `links` have an item with `term` in its title: one column for each link, because a statement holds more columns than a table can
/// have links.
fn question(links: &[&Through], term: &str) -> (String, SqlxValues) {
    Query::select()
        .exprs(links.iter().map(|link| any_titled(link, term)))
        .build_sqlx(PostgresQueryBuilder)
}

/// Does the plan of a filter leave few rows and find them for less than the plans of the `questions` cost? A question costs what reading
/// each of its parts to the end does, because that is what a word that no title holds takes; the cost of its top node counts only the way to
/// a first match.
fn few_and_cheap(filter: &Value, questions: &[Value]) -> bool {
    let cost = |node: &Value| node["Total Cost"].as_f64().unwrap_or(0.0);
    let parts = questions
        .iter()
        .filter_map(|plan| plan[0]["Plan"]["Plans"].as_array())
        .flatten();
    let asking: f64 = parts.map(cost).sum();
    plan_rows(filter) < MANY_ROWS && cost(&filter[0]["Plan"]) < asking
}

/// Are the rows of `c` that `filter` leaves better looked at one by one than after the questions about `terms`?
async fn look_up_by_key(
    conn: &mut PgConnection,
    c: &Collection,
    (links, terms): (&[&Through], &[String]),
    filter: &Condition,
) -> ApiResult<bool> {
    let whole = plan_of(conn, &c.collection, &Condition::all()).await?;
    if plan_rows(&whole) < MANY_ROWS {
        return Ok(true);
    }
    if filter.is_empty() {
        return Ok(false);
    }
    let left = plan_of(conn, &c.collection, filter).await?;
    let mut questions = Vec::new();
    for term in terms {
        questions.push(explain(conn, question(links, term)).await?);
    }
    Ok(few_and_cheap(&left, &questions))
}

/// The links of `through` that a `search` of the rows of `c` that `filter` leaves (over alias `t0`) has to look behind, for each term in its
/// order: all of them, by key, when the caller has few such rows and they are cheap to find, else those with a title that holds the term.
pub async fn links_of_terms(
    conn: &mut PgConnection,
    c: &Collection,
    (search, through): (&str, &[Through]),
    filter: &Condition,
) -> ApiResult<Vec<Vec<SearchedLink>>> {
    let links: Vec<&Through> = through.iter().filter(|l| goes_through(c, l)).collect();
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let terms = search::terms(search);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let by_key = look_up_by_key(conn, c, (&links, &terms), filter).await?;
    let searched = |link: &Through| SearchedLink {
        link: link.clone(),
        by_key,
    };
    if by_key {
        let all: Vec<SearchedLink> = links.into_iter().map(searched).collect();
        return Ok(vec![all; terms.len()]);
    }
    let mut of_terms = Vec::new();
    for term in terms {
        let (sql, values) = question(&links, &term);
        let found = sqlx::query_with(AssertSqlSafe(sql), values)
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| db_err(e, false))?;
        let mut kept = Vec::new();
        for (at, link) in links.iter().enumerate() {
            if found.try_get(at).map_err(|e| db_err(e, false))? {
                kept.push(searched(link));
            }
        }
        of_terms.push(kept);
    }
    Ok(of_terms)
}

#[cfg(test)]
mod tests {
    use super::few_and_cheap;
    use serde_json::{json, Value};

    // Closest tests: `linked_few_rows.rs` and `linked_search.rs`, on real plans; PostgreSQL gives no plan there that sits on a limit.
    #[test]
    fn a_filter_is_few_and_cheap_below_both_limits() {
        let filter =
            |rows: i64, cost: f64| json!([{"Plan": {"Plan Rows": rows, "Total Cost": cost}}]);
        let question = |parts: &[f64]| {
            let parts: Vec<Value> = parts.iter().map(|c| json!({"Total Cost": c})).collect();
            json!([{"Plan": {"Total Cost": 0.5, "Plans": parts}}])
        };
        let questions = [question(&[10.0, 20.0]), question(&[30.0])];
        assert!(few_and_cheap(&filter(4_999, 59.0), &questions));
        assert!(!few_and_cheap(&filter(5_000, 59.0), &questions));
        assert!(!few_and_cheap(&filter(4_999, 60.0), &questions));
        assert!(!few_and_cheap(&filter(4_999, 61.0), &questions));
        assert!(!few_and_cheap(&filter(1, 0.0), &[]));
    }
}
