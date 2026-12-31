//! Keys of 63 characters, the most PostgreSQL keeps of a name, that share their first 60 (issue #1857): every constraint and index belongs
//! to its own table and column, whatever it is called, and after a rename the old keys are free for a new collection or field.
//!
//! The closest test is `the_alias_is_written_with_the_time_of_the_data_model` in `alias_time.rs`: its keys are short, so no name is ever
//! cut, and its collection has no constraint and no index.

mod common;
#[allow(dead_code)] // The tests of the services use the rest of it.
#[path = "../../services/src/testing/logs.rs"]
mod logs;
#[path = "common/schema.rs"]
mod schema;

use headla_core::model::index::index_name;
use headla_core::model::rename::{apply, Change};
use headla_core::{Audit, Caller, Collection, Field, FieldType, Index};
use headla_db::{Db, PgSchemaRepository, SchemaRepository};

fn audit() -> Audit {
    Audit::new(&Caller::system(None), "update", "collections", "long")
}

/// A key of 63 characters whose first 60 are always the same for one `letter`.
fn long(letter: &str, end: &str) -> String {
    format!("{}{end}", letter.repeat(60))
}

fn text(name: &str) -> Field {
    Field::new(name, FieldType::String)
}

fn unique(name: &str, on: bool) -> Field {
    Field {
        unique: on,
        ..text(name)
    }
}

fn indexed(name: &str, on: bool) -> Field {
    Field {
        index: on,
        ..text(name)
    }
}

fn several(coll: &str, fields: [&str; 2]) -> Index {
    let fields = fields.map(String::from).to_vec();
    Index {
        name: index_name(coll, &fields),
        fields,
        unique: false,
    }
}

/// The collection `name`: a unique first field, an index on the second, and one on the second and the third.
async fn make(repo: &PgSchemaRepository, name: &str, [one, two, three]: [&str; 3]) {
    let c = Collection {
        collection: name.into(),
        fields: vec![
            Field::primary_key(),
            unique(one, true),
            indexed(two, true),
            text(three),
        ],
        indexes: vec![several(name, [two, three])],
        ..Default::default()
    };
    repo.create_collection(&c, audit()).await.unwrap();
}

async fn change(repo: &PgSchemaRepository, coll: &str, old: Field, new: Field) {
    repo.update_field(coll, &old, &new, audit()).await.unwrap();
}

/// Rename at once, with no old key that keeps working; the database holds the indexes the pure code predicts.
async fn rename(repo: &PgSchemaRepository, change: Change) {
    let before = repo.db.load_snapshot().await.unwrap();
    let after = apply(&before, &change, None, 0);
    repo.rename(&change, &after, None, audit()).await.unwrap();
    let now = repo.db.load_snapshot().await.unwrap();
    let indexes = |s: &headla_core::Snapshot| -> Vec<(String, Vec<Index>)> {
        let of = |c: &Collection| {
            let mut indexes = c.indexes.clone();
            indexes.sort_by(|a, b| a.name.cmp(&b.name));
            (c.collection.clone(), indexes)
        };
        let mut all: Vec<_> = s.collections.iter().map(of).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    assert_eq!(indexes(&now), indexes(&after));
}

/// The columns of `table` that have a unique constraint (`unique`) or are the first of an index of their own, as the catalogue has them.
async fn columns(db: &Db, table: &str, unique: bool) -> Vec<String> {
    let sql = "SELECT (SELECT string_agg(a.attname::text, '+' ORDER BY k.n) FROM unnest(x.indkey::int2[]) WITH ORDINALITY k(num, n)
                       JOIN pg_attribute a ON a.attrelid = x.indrelid AND a.attnum = k.num)
               FROM pg_index x JOIN pg_class i ON i.oid = x.indexrelid
               WHERE x.indrelid = $1::regclass AND NOT x.indisprimary AND i.relname NOT LIKE 'headla\\_%'
                 AND $2 = EXISTS (SELECT 1 FROM pg_constraint c WHERE c.conindid = x.indexrelid AND c.contype = 'u') ORDER BY 1";
    let found = sqlx::query_scalar(sql).bind(table).bind(unique);
    found.fetch_all(&db.pool).await.unwrap()
}

#[tokio::test]
async fn unique_on_and_off_changes_only_the_constraint_of_its_own_field() {
    let Some(db) = schema::schema("long_unique").await else {
        return;
    };
    let repo = PgSchemaRepository { db: db.clone() };
    let coll = long("c", "aaa");
    let (one, two, three) = (long("f", "aaa"), long("f", "bbb"), long("f", "ccc"));
    make(&repo, &coll, [&one, &two, &three]).await;
    let made = columns(&db, &coll, true).await;
    // Another change of a unique field makes no second constraint.
    let noted = Field {
        help_text: "One of a kind".into(),
        ..unique(&one, true)
    };
    change(&repo, &coll, unique(&one, true), noted).await;
    let still = columns(&db, &coll, true).await;
    change(&repo, &coll, unique(&three, false), unique(&three, true)).await;
    let both = columns(&db, &coll, true).await;
    change(&repo, &coll, unique(&one, true), unique(&one, false)).await;
    let other = columns(&db, &coll, true).await;
    change(&repo, &coll, unique(&three, true), unique(&three, false)).await;
    let none = columns(&db, &coll, true).await;
    db.drop_schema().await;
    assert_eq!(made, [one.as_str()], "it came with the column");
    assert_eq!(still, made);
    assert_eq!(both, [one, three.clone()]);
    assert_eq!(other, [three]);
    assert!(none.is_empty(), "{none:?}");
}

#[tokio::test]
async fn after_a_rename_the_old_keys_are_free_and_each_collection_keeps_its_own() {
    let Some(db) = schema::schema("long_rename").await else {
        return;
    };
    let repo = PgSchemaRepository { db: db.clone() };
    let (old, new) = (long("c", "aaa"), long("c", "bbb"));
    let (one, two, three) = (long("f", "aaa"), long("f", "bbb"), long("f", "ccc"));
    let moved = long("f", "ddd");
    make(&repo, &old, [&one, &two, &three]).await;
    let field = Change::Field {
        collection: old.clone(),
        old: two.clone(),
        new: moved.clone(),
    };
    rename(&repo, field).await;
    // The old key of the field is free, for its indexes too.
    let again = indexed(&two, true);
    let added = repo.add_field(&old, &again, None, 9, audit());
    added.await.unwrap();
    let index = several(&old, [&two, &three]);
    repo.add_index(&old, &index, audit()).await.unwrap();
    let whole = Change::Collection {
        old: old.clone(),
        new: new.clone(),
    };
    rename(&repo, whole).await;
    // And so is the key of the collection, with the same fields.
    make(&repo, &old, [&one, &two, &three]).await;
    change(&repo, &old, unique(&one, true), unique(&one, false)).await;
    change(&repo, &old, indexed(&two, true), indexed(&two, false)).await;
    let pair = |a: &str| format!("{a}+{three}");
    assert!(columns(&db, &old, true).await.is_empty());
    assert_eq!(columns(&db, &old, false).await, [pair(&two)]);
    assert_eq!(columns(&db, &new, true).await, [one.as_str()]);
    let kept = [two.clone(), pair(&two), moved.clone(), pair(&moved)];
    assert_eq!(columns(&db, &new, false).await, kept);
    // The renamed collection still finds its own: the constraint by its column, the indexes by their fields.
    repo.delete_collection(&old, audit()).await.unwrap();
    change(&repo, &new, unique(&one, true), unique(&one, false)).await;
    change(&repo, &new, indexed(&moved, true), indexed(&moved, false)).await;
    let index = several(&new, [&moved, &three]).name;
    repo.drop_index(&new, &index, audit()).await.unwrap();
    assert!(columns(&db, &new, true).await.is_empty());
    assert_eq!(columns(&db, &new, false).await, [two.clone(), pair(&two)]);
    db.drop_schema().await;
}

/// What another start of the project of `db` logs about keys that are too long.
async fn told(db: &Db) -> String {
    let (logged, _capture) = logs::capture_lines();
    common::another_process(db).await.pool.close().await;
    let all = logs::names(&logged).join("\n");
    let keys = all.split_once("keys=").map(|(_, keys)| keys.to_string());
    keys.unwrap_or_default()
}

/// How many indexes of the search by words `table` has.
async fn word_indexes(db: &Db, table: &str) -> i64 {
    let sql =
        "SELECT count(*) FROM pg_indexes WHERE tablename = $1 AND schemaname = current_schema()
                 AND indexname LIKE 'headla\\_fts\\_%'";
    let found = sqlx::query_scalar(sql).bind(table);
    found.fetch_one(&db.pool).await.unwrap()
}

fn word_text(name: &str, on: bool) -> Field {
    Field {
        full_text: on,
        ..Field::new(name, FieldType::Text)
    }
}

/// The keys of [`from_before`]: its own, that of its unique field and that of its text with the search by words.
fn cut_keys() -> [String; 3] {
    ["c", "f", "w"].map(|letter| letter.repeat(64))
}

/// A collection from before #1857, when a key could have 64 characters and PostgreSQL kept 63 of them (issue #1925).
fn from_before() -> Collection {
    let [collection, one, words] = cut_keys();
    let (one, words) = (unique(&one, true), word_text(&words, true));
    Collection {
        collection,
        fields: vec![Field::primary_key(), one, words],
        ..Default::default()
    }
}

/// A project with the collection [`from_before`]; None when the tests that need a database are skipped.
async fn cut(test: &str) -> Option<PgSchemaRepository> {
    let db = schema::schema(test).await?;
    let repo = PgSchemaRepository { db };
    let c = from_before();
    repo.create_collection(&c, audit()).await.unwrap();
    Some(repo)
}

/// Closest test: `unique_on_and_off_changes_only_the_constraint_of_its_own_field`, whose keys are whole in the catalogue, so its two sides
/// never differ.
#[tokio::test]
async fn what_belongs_to_a_cut_key_is_switched_off_and_made_again() {
    let [coll, one, words] = cut_keys();
    let Some(repo) = cut("long_cut").await else {
        return;
    };
    let (db, kept) = (&repo.db, &coll[..63]);
    let made = columns(db, kept, true).await;
    // Another search language makes the index again, and the old one goes.
    let mut german = from_before();
    german.search_language = "german".into();
    repo.update_collection(&german, audit()).await.unwrap();
    let in_german = word_indexes(db, kept).await;
    change(&repo, &coll, unique(&one, true), unique(&one, false)).await;
    let (on, off) = (word_text(&words, true), word_text(&words, false));
    change(&repo, &coll, on, off).await;
    let left = columns(db, kept, true).await;
    let left_of_words = word_indexes(db, kept).await;
    db.drop_schema().await;
    assert_eq!(made, [&one[..63]]);
    assert_eq!(in_german, 1);
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(left_of_words, 0);
}

/// Closest test: `after_a_rename_the_old_keys_are_free_and_each_collection_keeps_its_own`, whose old and new keys are always two names for
/// PostgreSQL; here the table and the column have the new name already.
#[tokio::test]
async fn cut_keys_are_named_at_each_start_until_they_are_renamed_to_what_is_kept_of_them() {
    let [coll, one, words] = cut_keys();
    let Some(repo) = cut("long_cut_rename").await else {
        return;
    };
    let (db, kept) = (&repo.db, &coll[..63]);
    let named = told(db).await;
    let field = |collection: &str, old: &str, new: &str| Change::Field {
        collection: collection.into(),
        old: old.into(),
        new: new.into(),
    };
    rename(&repo, field(&coll, &one, &one[..63])).await;
    let whole = Change::Collection {
        old: coll.clone(),
        new: kept.into(),
    };
    rename(&repo, whole).await;
    let named_after = told(db).await;
    rename(&repo, field(kept, &words, "words")).await;
    let named_last = told(db).await;
    let (on, off) = (unique(&one[..63], true), unique(&one[..63], false));
    change(&repo, kept, on.clone(), off.clone()).await;
    let left = columns(db, kept, true).await;
    change(&repo, kept, off, on).await;
    let again = columns(db, kept, true).await;
    db.drop_schema().await;
    let keys = format!("[\"{coll}\", \"{coll}.{one}\", \"{coll}.{words}\"]");
    assert!(named.starts_with(&keys), "{named}");
    // The field that was not renamed is named alone.
    let keys = format!("[\"{kept}.{words}\"]");
    assert!(named_after.starts_with(&keys), "{named_after}");
    assert_eq!(named_last, "", "a start with nothing to say is quiet");
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(again, [&one[..63]]);
}
