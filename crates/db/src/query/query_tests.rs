//! Filter JSON to SQL: bound parameters, relations, functions and refusals.
use super::*;
use headla_core::*;
use sea_query::{Expr, PostgresQueryBuilder, Query};
use serde_json::json;

#[path = "../../tests/common/articles.rs"]
pub(super) mod articles;

fn snap() -> Snapshot {
    let mut status = Field::new("status", FieldType::String);
    status.choices = vec!["draft".into(), "published".into()];
    articles::articles(vec![
        status,
        Field::new("title", FieldType::String),
        Field::new("views", FieldType::Integer),
        Field::new("tags", FieldType::Json),
    ])
}

/// The WHERE clause with values bound, as (sql, number of values).
fn bound(filter: serde_json::Value) -> (String, usize) {
    let cond = match filter_cond(&snap(), "articles", "t0", &filter, 0) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let (sql, values) = Query::select()
        .expr(Expr::cust("1"))
        .cond_where(cond)
        .to_owned()
        .build(PostgresQueryBuilder);
    (
        sql.split_once(" WHERE ")
            .map(|(_, w)| w.to_string())
            .unwrap_or_default(),
        values.0.len(),
    )
}

#[test]
fn operators_become_bound_sql() {
    let (sql, n) = bound(json!({"status": {"_eq": "published"}, "views": {"_gte": "100"}}));
    assert_eq!(sql, "\"t0\".\"status\" = $1 AND \"t0\".\"views\" >= $2");
    assert_eq!(n, 2);
    let (sql, _) = bound(
        json!({"_or": [{"title": {"_contains_any_case": "rust"}}, {"status": {"_is_null": true}}]}),
    );
    assert_eq!(
        sql,
        "(strpos(lower(\"t0\".\"title\"::text), lower($1)) > 0) OR \"t0\".\"status\" IS NULL"
    );
    let (sql, n) = bound(json!({"views": {"_in": "1,2,3"}}));
    assert_eq!(sql, "\"t0\".\"views\" IN ($1, $2, $3)");
    assert_eq!(n, 3);
    let (sql, _) = bound(json!({"status": "draft"}));
    assert_eq!(sql, "\"t0\".\"status\" = $1");
}

#[test]
fn relations_and_functions() {
    let (sql, n) = bound(json!({"author": {"name": {"_eq": "Mara"}}}));
    assert_eq!(
        sql,
        "\"t0\".\"author\" IN (SELECT \"t1\".\"id\" FROM \"authors\" AS \"t1\" WHERE \"t1\".\"name\" = $1)"
    );
    assert_eq!(n, 1);
    let (sql, n) = bound(json!({"status": {"_in": {"_fn": "auth.roles"}}}));
    assert_eq!(sql, "\"t0\".\"status\"::text = ANY(auth.roles())");
    assert_eq!(n, 0);
}

#[test]
fn injection_stays_a_value() {
    let (sql, n) = bound(json!({"title": {"_eq": "x'; DROP TABLE articles; --"}}));
    assert_eq!(sql, "\"t0\".\"title\" = $1");
    assert_eq!(n, 1);
    let text = condition_sql(&snap(), "articles", &json!({"title": {"_eq": "it's"}}));
    assert_eq!(
        text.ok().as_deref(),
        Some("\"articles\".\"title\" = E'it\\'s'")
    );
}

#[test]
fn bad_filters_are_refused() {
    let s = snap();
    for f in [
        json!({"nope": {"_eq": 1}}),
        json!({"views": {"_eq": "many"}}),
        json!({"views": {"_like": 1}}),
        json!({"status": {"_eq": {"_fn": "pg_sleep"}}}),
        json!({"_and": "x"}),
    ] {
        assert!(
            matches!(
                filter_cond(&s, "articles", "t0", &f, 0),
                Err(ApiError::InvalidQuery(_))
            ),
            "{f}"
        );
    }
}

/// The ORDER BY of `sort` on articles (the item lists' `sort` parameter).
pub(super) fn order_by(sort: &[&str]) -> Result<String, ApiError> {
    order(sort, false)
}

/// The ORDER BY of `sort` on articles; `through` lets it reach into related items.
fn order(sort: &[&str], through: bool) -> Result<String, ApiError> {
    let s = snap();
    let c = s.collection("articles").cloned().unwrap_or_default();
    let mut sel = Query::select().expr(Expr::cust("1")).to_owned();
    let sort: Vec<String> = sort.iter().map(|s| s.to_string()).collect();
    if through {
        apply_order_in(&mut sel, &c, "t0", &sort, Some(&s))?;
    } else {
        apply_order(&mut sel, &c, "t0", &sort)?;
    }
    let (sql, _) = sel.build(PostgresQueryBuilder);
    Ok(sql
        .split_once(" ORDER BY ")
        .map(|(_, o)| o.to_string())
        .unwrap_or_default())
}

#[test]
fn sort_orders_text_without_case_numbers_by_value_and_nulls_by_direction() {
    assert_eq!(order_by(&[]).as_deref(), Ok("\"t0\".\"id\" ASC"));
    assert_eq!(
        order_by(&["title", "-views"]).as_deref(),
        Ok("lower(\"t0\".\"title\") ASC NULLS FIRST, \"t0\".\"views\" DESC NULLS LAST, \"t0\".\"id\" ASC")
    );
    assert_eq!(
        order_by(&["tags"]).as_deref(),
        Ok("CAST(\"t0\".\"tags\" AS text) ASC NULLS FIRST, \"t0\".\"id\" ASC")
    );
}

#[test]
fn sorting_by_an_unknown_field_is_refused() {
    assert!(matches!(order_by(&["nope"]), Err(ApiError::InvalidQuery(m)) if m.contains("nope")));
    assert!(matches!(order_by(&["-"]), Err(ApiError::InvalidQuery(_))));
}

/// The link `field` to the authors, whose title is their name, looked behind in the way PostgreSQL chooses.
fn link_to_authors(field: &str) -> SearchedLink {
    SearchedLink {
        by_key: false,
        link: headla_core::items::search::Through {
            field: field.into(),
            collection: "authors".into(),
            display: "name".into(),
        },
    }
}

#[test]
fn search_matches_text_and_numbers() {
    let s = snap();
    let c = s.collection("articles").cloned().unwrap_or_default();
    let through = [link_to_authors("author")];
    let sql_in = |c: &Collection, q: &str, through: &[SearchedLink]| {
        let (sql, _) = Query::select()
            .expr(Expr::cust("1"))
            .cond_where(search_cond(
                c,
                "t0",
                q,
                &[through.to_vec()],
                headla_core::time::DateOrder::Ymd,
            ))
            .build(PostgresQueryBuilder);
        sql
    };
    let text = |q: &str| sql_in(&c, q, &[]);
    // Text is matched with ILIKE (a trigram index answers it); a whole number is compared as it is (no cast, so an index on the column can be used).
    assert!(text("rust").contains("\"t0\".\"title\" ILIKE $"));
    assert!(!text("rust").contains("\"t0\".\"views\" = $"));
    assert!(text("42").contains("\"t0\".\"views\" = $"));
    assert!(!text("42").contains("double precision"));
    // JSON is not searched by default, and a field switched off is never looked at.
    assert!(!text("rust").contains("\"t0\".\"tags\""));
    let mut off = c.clone();
    off.fields
        .iter_mut()
        .filter(|f| f.field == "title")
        .for_each(|f| f.searchable = false);
    assert!(!sql_in(&off, "rust", &[]).contains("\"t0\".\"title\""));
    // A link is searched by the title of the item it points to: one EXISTS over the related table.
    let linked = sql_in(&c, "mara", &through);
    assert!(
        linked.contains("EXISTS(SELECT 1 FROM \"authors\" AS \"r\" WHERE \"r\".\"id\" = \"t0\".\"author\" AND (\"r\".\"name\" ILIKE $"),
        "{linked}"
    );
    // A link field that is switched off adds no EXISTS, even when the service named it.
    off.fields
        .iter_mut()
        .filter(|f| f.field == "author")
        .for_each(|f| f.searchable = false);
    assert!(!sql_in(&off, "mara", &through).contains("EXISTS"));
}

// Closest test: `search_matches_text_and_numbers` above; it is near the 50-line limit, so the fields without a column get their own case.
#[test]
fn a_searchable_field_without_a_column_adds_no_condition_and_no_exists() {
    let mut books = Field::new("books", FieldType::O2m);
    books.related_collection = Some("authors".into());
    assert!(
        books.searchable,
        "on by default, like any field that is not JSON"
    );
    let c = Collection {
        collection: "shelves".into(),
        fields: vec![Field::primary_key(), books],
        ..Default::default()
    };
    // The service names the field as a link to search through; it has no column to compare with the related key.
    let through = [link_to_authors("books")];
    let (sql, values) = Query::select()
        .expr(Expr::cust("1"))
        .cond_where(search_cond(
            &c,
            "t0",
            "mara",
            &[through.to_vec()],
            headla_core::time::DateOrder::Ymd,
        ))
        .build(PostgresQueryBuilder);
    assert!(!sql.contains("\"books\""), "{sql}");
    assert!(!sql.contains("EXISTS"), "{sql}");
    // No field can hold the term, so the term matches nothing: the whole condition is one bound `false`.
    assert_eq!(sql, "SELECT 1 WHERE $1");
    assert_eq!(values.0, vec![sea_query::Value::Bool(Some(false))]);
}

// Closest test: `search_matches_text_and_numbers`; near the 50-line limit, its articles have no day, so issue #292 gets its own case.
#[test]
fn a_day_with_the_year_last_is_searched_in_the_order_given() {
    use headla_core::time::DateOrder;
    let seen = Field::new("seen", FieldType::DateTime);
    let c = Collection {
        collection: "visits".into(),
        fields: vec![Field::primary_key(), seen],
        ..Default::default()
    };
    let sql = |q: &str, order| {
        Query::select()
            .expr(Expr::cust("1"))
            .cond_where(search_cond(&c, "t0", q, &[], order))
            .build(PostgresQueryBuilder)
            .0
    };
    assert!(sql("11/29/2026", DateOrder::Mdy).contains("\"t0\".\"seen\" >= CAST("));
    assert!(sql("29/11/2026", DateOrder::Dmy).contains("\"t0\".\"seen\" >= CAST("));
    // In another order the text is no day, and no other field can hold it: nothing is found.
    assert_eq!(sql("11/29/2026", DateOrder::Dmy), "SELECT 1 WHERE $1");
}

/// The ORDER BY of `sort` on articles when the sort may reach into related items.
fn order_through(sort: &[&str]) -> Result<String, ApiError> {
    order(sort, true)
}

#[test]
fn a_relation_sorts_by_a_field_of_the_related_item() {
    assert_eq!(
        order_through(&["author.name"]).as_deref(),
        Ok("(SELECT lower(\"r\".\"name\") FROM \"authors\" AS \"r\" WHERE \"r\".\"id\" = \"t0\".\"author\" LIMIT $1) ASC NULLS FIRST, \"t0\".\"id\" ASC")
    );
    let down = order_through(&["-author.name", "title"]).unwrap_or_default();
    assert!(
        down.starts_with("(SELECT lower(\"r\".\"name\")")
            && down.contains(" DESC NULLS LAST, lower(\"t0\".\"title\") ASC"),
        "{down}"
    );
}

#[test]
fn a_sort_through_a_relation_that_cannot_be_followed_is_refused() {
    for bad in [
        "title.name",
        "author.nope",
        "author.id.x",
        "nope.name",
        "author.",
        ".name",
        "author.name.x",
    ] {
        assert!(
            matches!(order_through(&[bad]), Err(ApiError::InvalidQuery(_))),
            "{bad}"
        );
    }
    // Without the other collections to look in, a dotted key is an unknown field.
    assert!(matches!(
        order_by(&["author.name"]),
        Err(ApiError::InvalidQuery(_))
    ));
}
