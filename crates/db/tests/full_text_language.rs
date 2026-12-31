//! The search language of a collection (issue #293): a long text of an English collection is found by the stems of its words, one of a
//! `simple` collection only by its whole words and its letters; the full-text index is made in the language of the collection, made again
//! when the language changes, and answers the search; a language PostgreSQL does not have is refused and changes nothing. Only a long text
//! whose `full_text` switch is on has the index and is found by its words; another is found by its letters only.
// Closest test: `a_long_text_field_made_after_the_start_has_its_index_at_once_and_a_word_search_uses_it` in `full_text_start.rs`, which also
// makes a collection with a long text through the repository and reads its index; that file is at 247 lines, and two collections in two
// languages, a change of language and a refused one take it past 300.

mod common;
#[path = "common/words.rs"]
mod words;

use headla_core::{Audit, Caller, Collection, Field, FieldType};
use headla_db::{Db, PgSchemaRepository, SchemaRepository};
use sqlx::{AssertSqlSafe, Executor};
use words::{fresh, plan_of};

/// A collection `name` with a long text `body` found by its words and a long text `summary` that is not, searched in `language`.
fn docs(name: &str, language: &str) -> Collection {
    Collection {
        collection: name.into(),
        search_language: language.into(),
        fields: vec![
            Field::primary_key(),
            words::body(),
            Field::new("summary", FieldType::Text),
        ],
        ..Default::default()
    }
}

fn audit(name: &str) -> Audit {
    Audit::new(&Caller::system(None), "update", "collections", name)
}

/// The definitions of the full-text indexes of table `name`.
async fn indexes(db: &Db, name: &str) -> Vec<String> {
    let sql = "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = $1 AND indexname LIKE 'headla\\_fts\\_%'";
    sqlx::query_scalar(sql)
        .bind(name)
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// The texts the search of `term` finds in `c` (ranked as a list is), in alphabetical order.
async fn found(db: &Db, c: &Collection, term: &str) -> Vec<String> {
    let mut texts: Vec<String> = words::ranked(db, c, "body", term).await;
    texts.sort();
    texts
}

/// Make `c` through the repository and give it the texts every case below reads.
async fn made(db: &Db, repo: &PgSchemaRepository, c: &Collection) {
    let audit = Audit::new(
        &Caller::system(None),
        "create",
        "collections",
        &c.collection,
    );
    let result = repo.create_collection(c, audit).await;
    assert!(result.is_ok(), "{result:?}");
    let rows = format!(
        "INSERT INTO {} (body, summary) VALUES ('We run every morning', ''), ('She was running late', ''), ('Ruined plans', ''), \
         ('Quiet', 'We run daily')",
        c.collection
    );
    db.pool.execute(AssertSqlSafe(rows)).await.unwrap();
}

#[tokio::test]
async fn an_english_collection_finds_a_word_by_its_stem_and_a_simple_one_by_its_whole_word_only() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let (db, repo) = fresh(&format!("headla_it_fts_lang_{}", std::process::id())).await;
    let (english, simple) = (docs("posts", "english"), docs("notes", ""));
    made(&db, &repo, &english).await;
    made(&db, &repo, &simple).await;
    let defs = indexes(&db, "posts").await;
    assert_eq!(defs.len(), 1, "only the long text switched on: {defs:?}");
    assert!(
        defs[0].contains(r#"USING gin (to_tsvector('english'::regconfig, "left"(body, 50000)))"#),
        "{defs:?}"
    );
    assert!(indexes(&db, "notes").await[0].contains("to_tsvector('simple'::regconfig"));
    // "running" is not in "We run every morning" as letters: only the stem of the English collection finds it, and "runs" finds both. The
    // summary "We run daily" is switched off, so it is found by its letters only, never by its stem.
    assert_eq!(
        found(&db, &english, "running").await,
        ["She was running late", "We run every morning"]
    );
    assert_eq!(
        found(&db, &simple, "running").await,
        ["She was running late"]
    );
    assert_eq!(found(&db, &english, "runs").await.len(), 2);
    assert!(found(&db, &simple, "runs").await.is_empty());
    // Nothing the letters found before is lost: "run" is still in "Ruined" for neither, but in the three texts with "run".
    assert_eq!(found(&db, &simple, "run").await.len(), 3);
    assert_eq!(found(&db, &english, "run").await.len(), 3);
    // A term is its words, never an operator of a web search: "-morning" is the word "morning", not "every text without morning".
    assert_eq!(
        found(&db, &english, "-morning").await,
        ["We run every morning"]
    );
    // The stem search is answered by the index of the collection's language.
    db.pool.execute("INSERT INTO posts (body) SELECT 'lorem ' || md5(g::text) FROM generate_series(1, 10000) g").await.unwrap();
    db.pool.execute("ANALYZE posts").await.unwrap();
    let plan = plan_of(&db, &english, "running").await;
    assert!(
        plan.contains("headla_fts_"),
        "the English index answers: {plan}"
    );
    db.drop_schema().await;
}

#[tokio::test]
async fn a_change_of_language_makes_the_index_again_and_an_unknown_language_is_refused() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let (db, repo) = fresh(&format!("headla_it_fts_switch_{}", std::process::id())).await;
    made(&db, &repo, &docs("notes", "simple")).await;
    let german = docs("notes", "german");
    let changed = repo.update_collection(&german, audit("notes")).await;
    assert!(changed.is_ok(), "{changed:?}");
    let defs = indexes(&db, "notes").await;
    assert_eq!(defs.len(), 1, "the old index is dropped: {defs:?}");
    assert!(
        defs[0].contains("to_tsvector('german'::regconfig"),
        "{defs:?}"
    );
    let stored: String = sqlx::query_scalar(
        "SELECT search_language FROM headla_collections WHERE collection = 'notes'",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(stored, "german");
    // The same language again keeps the index as it is (nothing is built again).
    repo.update_collection(&german, audit("notes"))
        .await
        .unwrap();
    assert_eq!(indexes(&db, "notes").await, defs);
    let refused = repo
        .update_collection(&docs("notes", "klingon"), audit("notes"))
        .await;
    let errors = refused
        .as_ref()
        .map_err(|e| e.field_errors())
        .err()
        .unwrap_or_default();
    assert!(
        errors.iter().any(|e| e.field == "search_language"),
        "{refused:?}"
    );
    assert_eq!(
        indexes(&db, "notes").await,
        defs,
        "a refused language changes nothing"
    );
    // A start's job finds every index in place: the one of the collection's language counts as made.
    assert_eq!(db.index_long_texts().await.unwrap(), 0);
    db.drop_schema().await;
}
