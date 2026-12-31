//! The full-text part of the search (issue #29): a long text is also matched by its words through a `tsvector` (which a GIN index answers), and a
//! list that is searched without a sort is ranked by how much the words weigh in its text fields.
// Closest test: `search_matches_text_and_numbers` in `query_tests.rs`; that file is at 279 lines, so these cases have their own file.
use super::*;
use crate::query::search_cond;
use headla_core::*;
use sea_query::{Expr, PostgresQueryBuilder, Query};

/// A collection with a short text (`title`), a long text found by its words (`body`), a number and JSON.
fn posts() -> Collection {
    let mut body = Field::new("body", FieldType::Text);
    body.full_text = true;
    Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            body,
            Field::new("views", FieldType::Integer),
            Field::new("tags", FieldType::Json),
        ],
        ..Default::default()
    }
}

fn where_of(c: &Collection, search: &str) -> String {
    Query::select()
        .expr(Expr::cust("1"))
        .cond_where(search_cond(
            c,
            "t0",
            search,
            &[],
            headla_core::time::DateOrder::Ymd,
        ))
        .to_owned()
        .build(PostgresQueryBuilder)
        .0
}

fn rank_of(c: &Collection, search: &str) -> Option<String> {
    let rank = rank_expr(c, "t0", search)?;
    let (sql, _) = Query::select()
        .expr(rank)
        .to_owned()
        .build(PostgresQueryBuilder);
    Some(sql)
}

#[test]
fn a_long_text_is_also_matched_by_its_words_through_a_tsvector_and_a_short_text_by_its_letters_only(
) {
    let sql = where_of(&posts(), "rust");
    assert!(
        sql.contains("to_tsvector('simple'::regconfig, left(\"t0\".\"body\", 50000)) @@ websearch_to_tsquery('simple'::regconfig, $"),
        "{sql}"
    );
    assert!(
        sql.contains("\"t0\".\"body\" ILIKE $"),
        "nothing the letters find is lost: {sql}"
    );
    assert!(sql.contains("\"t0\".\"title\" ILIKE $"), "{sql}");
    assert!(
        !sql.contains("to_tsvector('simple'::regconfig, \"t0\".\"title\")"),
        "a short text keeps its trigram index only: {sql}"
    );
}

// Closest test: `a_long_text_is_also_matched_by_its_words_through_a_tsvector_and_a_short_text_by_its_letters_only` above, which
// sets up the same `posts`; with these cases (issue #293) it ran over the 50-line limit, so they have a test of their own.
#[test]
fn a_switched_off_long_text_is_matched_by_its_letters_and_the_language_of_the_collection_reaches_the_sql_only_as_a_plain_name(
) {
    // A long text whose `full_text` switch is off is found by its letters only: it has no index on its words (issue #293).
    let mut off = posts();
    off.fields.iter_mut().for_each(|f| f.full_text = false);
    let sql = where_of(&off, "rust");
    assert!(
        !sql.contains("to_tsvector") && sql.contains("\"t0\".\"body\" ILIKE $"),
        "{sql}"
    );
    // Nor is it ranked by its words (review of #293): no `ts_rank` term over a `tsvector` that has no index.
    let rank = rank_of(&off, "rust").unwrap_or_default();
    assert!(
        !rank.contains("\"body\"") && rank.contains("\"title\""),
        "{rank}"
    );
    // A collection searched in English reads the text and the term in English (issue #293); a language that is not a plain name never
    // reaches the SQL.
    let english = Collection {
        search_language: "english".into(),
        ..posts()
    };
    let sql = where_of(&english, "running");
    assert!(sql.contains("to_tsvector('english'::regconfig, left(\"t0\".\"body\", 50000)) @@ websearch_to_tsquery('english'::regconfig, $"), "{sql}");
    assert!(
        sql.contains("\"t0\".\"body\" ILIKE $") && !sql.contains("'simple'"),
        "{sql}"
    );
    let rank = rank_of(&english, "running").unwrap_or_default();
    assert!(
        rank.contains("to_tsvector('english'::regconfig") && !rank.contains("'simple'"),
        "{rank}"
    );
    let odd = Collection {
        search_language: "english'); DROP TABLE posts; --".into(),
        ..posts()
    };
    let sql = where_of(&odd, "rust") + &rank_of(&odd, "rust").unwrap_or_default();
    assert!(
        !sql.contains("DROP") && sql.contains("'simple'::regconfig"),
        "{sql}"
    );
}

#[test]
fn the_rank_weighs_a_word_in_a_short_text_above_one_in_a_long_text_and_leaves_out_what_is_not_searched(
) {
    let c = posts();
    assert_eq!(rank_of(&c, ""), None, "nothing typed, nothing to rank by");
    assert_eq!(rank_of(&c, "   "), None);
    let sql = rank_of(&c, "rust \"two words\"").unwrap_or_default();
    let title = "ts_rank(setweight(to_tsvector('simple'::regconfig, left(coalesce(\"t0\".\"title\", ''), 50000)), 'A'), websearch_to_tsquery('simple'::regconfig, $";
    let body = "ts_rank(setweight(to_tsvector('simple'::regconfig, left(coalesce(\"t0\".\"body\", ''), 50000)), 'D'), websearch_to_tsquery('simple'::regconfig, $";
    assert_eq!(sql.matches(title).count(), 2, "one for each term: {sql}");
    assert_eq!(sql.matches(body).count(), 2, "{sql}");
    assert!(!sql.contains("views") && !sql.contains("tags"), "{sql}");
    let mut off = c.clone();
    off.fields
        .iter_mut()
        .filter(|f| f.field == "body")
        .for_each(|f| f.searchable = false);
    let sql = rank_of(&off, "rust").unwrap_or_default();
    assert!(
        !sql.contains("body"),
        "a field switched off is not ranked: {sql}"
    );
    // The rank and the search read one set of fields (`searched`, review round 2 of #29): what is not searched is not ranked either.
    let found = where_of(&off, "rust");
    assert!(
        !found.contains("body") && found.contains("title") && sql.contains("title"),
        "{found}"
    );
    let numbers = Collection {
        fields: vec![
            Field::primary_key(),
            Field::new("views", FieldType::Integer),
        ],
        ..Default::default()
    };
    assert_eq!(rank_of(&numbers, "42"), None, "no text field, no rank");
}
