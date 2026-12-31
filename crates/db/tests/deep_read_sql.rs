//! The SQL of a deep read equals a copy recorded before the expansion moved from the database crate to the item service
//! (`deep_read_sql.golden.txt`, issue #198): the select of the source collection with its filter, and the one batched select
//! of the targets of a relation field (`WHERE id IN (...)`, one query for all the rows, never one for each). The text is what
//! reaches PostgreSQL, so a change here changes every deep read. To record the file again after a deliberate change run
//! `cargo test -p headla-db --test deep_read_sql -- --ignored bless`.

use headla_core::Snapshot;
use headla_db::items::ItemRows;
use sea_query::{Condition, PostgresQueryBuilder};
use std::path::PathBuf;

/// The select that reads the targets of a batch of rows: the keys of the kind, each once.
fn targets(coll: &str, ids: Vec<i64>) -> String {
    let keys = ids.into_iter().map(headla_core::Key::Number).collect();
    ItemRows::of(&Snapshot::default(), coll)
        .by_ids(keys)
        .map(|s| s.to_string(PostgresQueryBuilder))
        .unwrap_or_else(|e| e.to_string())
}

/// One line for each collection and batch.
fn recorded() -> String {
    let mut out = String::new();
    for coll in ["authors", "owners", "site_settings"] {
        for ids in [vec![1], vec![1, 3], vec![2, 5, 9, 11]] {
            out.push_str(&format!(
                "{coll} {ids:?} => {}\n",
                targets(coll, ids.clone())
            ));
        }
    }
    let all = ItemRows::of(&Snapshot::default(), "articles").matching(Condition::all());
    let all = all.to_string(PostgresQueryBuilder);
    out.push_str(&format!("articles (no filter) => {all}\n"));
    out
}

fn golden_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("tests/deep_read_sql.golden.txt")
}

#[test]
fn the_sql_of_a_deep_read_equals_the_recorded_copy() {
    let now = recorded();
    headla_testroot::recorded::assert_same(&golden_path(), &now, 10);
}

#[test]
#[ignore = "writes the recorded file"]
fn bless() {
    headla_testroot::recorded::bless(&golden_path(), &recorded());
}
