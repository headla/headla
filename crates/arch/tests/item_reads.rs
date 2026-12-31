//! A whole row of an item is read with the exact columns of its collection (issue #1855), over the real tree and on planted text. The
//! closest test is `item_writes.rs`, which holds the column check of a write to the access crate and reads no SQL.

use headla_arch::item_reads::{unused_names, whole_rows_as_json};
use headla_arch::source_scan::{files, rust_sources};

fn sources() -> Vec<(String, String)> {
    let mut all = rust_sources();
    all.extend(files("migrations", &["sql"]));
    all
}

#[test]
fn a_whole_row_of_an_item_is_read_with_its_exact_columns_only() {
    let sources = sources();
    let read = |path: &str| sources.iter().any(|(p, _)| p == path);
    assert!(read("crates/db/src/repositories/items/select.rs"));
    assert!(sources.iter().any(|(p, _)| p.starts_with("migrations/")));
    let faults = whole_rows_as_json(&sources);
    assert!(
        faults.is_empty(),
        "read the row through `ItemRows`, which keeps every digit of a decimal, or name what it is in `KNOWN` \
         (crates/arch/src/item_reads.rs): {faults:#?}"
    );
    assert_eq!(unused_names(&sources), Vec::<String>::new());
}

#[test]
fn a_planted_read_of_a_whole_row_is_found() {
    let text = "// to_jsonb(t0) in a comment\n\
        \"SELECT to_jsonb(t0) FROM x t0\"\n\
        \"SELECT jsonb_agg(t ORDER BY id)\"\n\
        \"SELECT row_to_json(t.*)\"\n\
        \"SELECT json_agg( DISTINCT t)\"\n\
        \"SELECT to_jsonb(\\\"t\\\")::text\"\n\
        \"SELECT to_jsonb(count(*)), to_jsonb(max($1)), jsonb_agg(t.id)\"\n\
        -- to_jsonb(t) in a comment of a migration\n\
        \"SELECT own_to_jsonb(t), to_json(item_row2, true), to_jsonb()\"\n";
    let planted = [
        "crates/db/src/repositories/items/history.rs",
        "crates/db/src/repositories/items/select.rs",
        "crates/db/tests/batch.rs",
        "crates/arch/src/item_reads.rs",
        "migrations/0001_initial.sql",
    ]
    .map(|path| (path.to_string(), text.to_string()));
    let lines = ["2: t0", "3: t", "4: t", "5: t", "6: t", "9: item_row2"];
    let at = |path: &str| lines.map(|l| format!("{path}:{l}"));
    let mut wanted = at(&planted[0].0).to_vec();
    wanted.extend(at(&planted[4].0));
    assert_eq!(whole_rows_as_json(&planted), wanted);
}

#[test]
fn a_known_name_is_known_in_its_own_file_only_and_has_to_be_used() {
    let sql = "\"SELECT to_jsonb(u) FROM headla_users u\"\n";
    let sources = [
        "crates/db/src/repositories/users/user.rs",
        "crates/db/src/repositories/users/link.rs",
    ]
    .map(|path| (path.to_string(), sql.to_string()));
    let found = whole_rows_as_json(&sources);
    assert_eq!(found, ["crates/db/src/repositories/users/link.rs:1: u"]);
    let gone = unused_names(&sources);
    assert!(gone.contains(&"crates/db/src/repositories/users/link.rs: NEW".to_string()));
    assert!(!gone.iter().any(|g| g.ends_with("user.rs: u")), "{gone:?}");
}
