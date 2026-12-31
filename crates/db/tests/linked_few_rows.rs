//! A search of few rows that goes through a link looks up the related item of each row by its key and never reads the whole related table
//! (issues #1777 and #1831): in a small collection, in one just below the size from which the related titles are asked first, and in a large one
//! that the filter of the request narrows to a few rows.
//!
//! The closest test program is `linked_search.rs`, whose searched collection is large and its related one small; this rule is about the opposite,
//! it is read through the repository so that the filter of the request counts, and that file is near the 300-line limit.

mod common;

use headla_core::items::search::Through;
use headla_core::*;
use headla_db::{Db, Found, ItemRepository, Page, PgItemRepository, Reader};
use sqlx::AssertSqlSafe;

/// 10,000 loans of 100,000 books. The anonymous role may read the books with an even number, so PostgreSQL may not use the trigram index of their
/// titles for it (`ILIKE` is not leakproof). The policy refuses to look at the last book, which nobody has lent: a statement that reads all of
/// the books fails, and one that looks them up by their keys does not.
const TABLES: &str = "
    CREATE TABLE books (id bigint PRIMARY KEY, name text, shown boolean);
    INSERT INTO books SELECT g, 'Book b' || g || 'x', g % 2 = 0 FROM generate_series(1, 100000) g;
    SELECT headla_trgm_index('books', 'name');
    CREATE TABLE loans (id bigint PRIMARY KEY, book bigint, note text);
    INSERT INTO loans SELECT g, g, 'lorem' FROM generate_series(1, 10000) g;
    ANALYZE books; ANALYZE loans;
    CREATE FUNCTION not_the_last(id bigint) RETURNS boolean LANGUAGE plpgsql STABLE COST 1 AS $$
        BEGIN
            IF id = 100000 THEN RAISE EXCEPTION 'all of the books were read'; END IF;
            RETURN true;
        END $$;
    GRANT EXECUTE ON FUNCTION not_the_last TO headla_anon;
    GRANT SELECT ON books, loans TO headla_anon;
    ALTER TABLE books ENABLE ROW LEVEL SECURITY;
    CREATE POLICY shown ON books FOR SELECT TO headla_anon USING (not_the_last(id) AND shown)";

/// What the anonymous role gets for the loans with the parameters `asked`.
async fn page(items: &PgItemRepository, asked: &[(&str, &str)]) -> ApiResult<Page> {
    let loans = Collection {
        collection: "loans".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("book", FieldType::M2o),
            Field::new("note", FieldType::String),
        ],
        ..Default::default()
    };
    let snap = Snapshot {
        collections: vec![loans.clone()],
        ..Default::default()
    };
    let reader = Reader {
        snap: &snap,
        caller: &Caller::anon(),
    };
    let pairs: Vec<(String, String)> = asked
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mut q = Query::parse(&pairs).unwrap();
    q.search_through = vec![Through {
        field: "book".into(),
        collection: "books".into(),
        display: "name".into(),
    }];
    items.list(&reader, &loans, &q).await
}

/// How many loans the anonymous role finds with `search` among those that `filter` lets through; None when the read failed, because it
/// read all of the books.
async fn found(items: &PgItemRepository, filter: Option<&str>, search: &str) -> Option<usize> {
    let mut asked = vec![("search", search)];
    asked.extend(filter.map(|f| ("filter", f)));
    match page(items, &asked).await.ok()?.found {
        Found::Rows(rows) => Some(rows.len()),
        Found::Aggregate(_) => None,
    }
}

/// Leave the first `rows` loans, with their exact number in the statistics.
async fn cut(db: &Db, rows: i64) {
    let delete = format!("DELETE FROM loans WHERE id > {rows}");
    for sql in [delete.as_str(), "VACUUM (FULL, ANALYZE) loans"] {
        let sql = AssertSqlSafe(sql.to_string());
        sqlx::raw_sql(sql).execute(&db.pool).await.unwrap();
    }
}

#[tokio::test]
async fn a_search_of_few_rows_looks_up_their_related_items_and_never_reads_all_of_them() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("linked_few").await;
    sqlx::raw_sql(TABLES).execute(&db.pool).await.unwrap();
    let items = PgItemRepository { db: db.clone() };
    // The check itself: many rows ask the titles of all books first, and that is seen.
    assert_eq!(found(&items, None, "zz9").await, None);
    let first_fifty = Some(r#"{"id":{"_lte":50}}"#);
    // No index finds these fifty, but reading all loans for them is still cheaper than reading all books.
    let of_fifty_books = Some(r#"{"book":{"_lte":50}}"#);
    // Book 8 is lent and shown, book 7 is lent and hidden, book 90000 is not lent, and no title holds the last word.
    let words = ["b8x", "lorem b8x", "b7x", "b90000x", "zz9"];
    let mut wrong = Vec::new();
    for (rows, filter) in [
        (10_000, first_fifty),
        (10_000, of_fifty_books),
        (4_999, None),
        (1_000, None),
        (50, None),
    ] {
        cut(&db, rows).await;
        let mut counts = Vec::new();
        for word in words {
            counts.push(found(&items, filter, word).await);
        }
        if counts != [Some(1), Some(1), Some(0), Some(0), Some(0)] {
            wrong.push((rows, filter, counts));
        }
    }
    assert!(wrong.is_empty(), "rows and what each word found: {wrong:?}");
    db.drop_schema().await;
}

/// The same plan answers `count=estimate`: the rows that PostgreSQL expects, which are exact for a whole table right after its analysis.
#[tokio::test]
async fn the_estimate_of_a_list_is_what_the_planner_expects() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("linked_few_estimate").await;
    sqlx::raw_sql(TABLES).execute(&db.pool).await.unwrap();
    cut(&db, 1_000).await;
    let items = PgItemRepository { db: db.clone() };
    let all = page(&items, &[("count", "estimate")]).await.unwrap();
    assert_eq!(all.count, serde_json::json!({"estimate": 1_000}));
    db.drop_schema().await;
}
