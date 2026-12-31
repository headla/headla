//! Which alias `made_at` reads the time from (issue #739): only the one that matches the rename in kind, collection, old key
//! and new key, never one that matches in all but one of them.
//!
//! The closest test is `crates/db/tests/alias_time.rs`, which renames through the database and finds one alias only. It cannot
//! be extended: `made_at` is private to this module, and that test cannot place decoy aliases in the data model after the
//! rename. This test builds the data model by hand, so it needs no database.

use super::made_at;
use headla_core::model::{rename::Change, AliasKind};
use headla_core::{ApiError, KeyAlias, Snapshot};

fn alias(kind: AliasKind, collection: &str, (old, new): (&str, &str), created: i64) -> KeyAlias {
    KeyAlias {
        kind,
        collection: collection.into(),
        old_key: old.into(),
        new_key: new.into(),
        expires: 9_999_999_999,
        created,
    }
}

/// Aliases that match the rename of `posts.title` to `posts.headline` in all but one part.
fn decoys() -> Vec<KeyAlias> {
    vec![
        alias(AliasKind::Collection, "posts", ("title", "headline"), 1),
        alias(AliasKind::Field, "pages", ("title", "headline"), 2),
        alias(AliasKind::Field, "posts", ("name", "headline"), 3),
        alias(AliasKind::Field, "posts", ("title", "heading"), 4),
    ]
}

fn change() -> Change {
    Change::Field {
        collection: "posts".into(),
        old: "title".into(),
        new: "headline".into(),
    }
}

#[test]
fn made_at_reads_the_alias_that_matches_in_every_part() {
    let mut aliases = decoys();
    aliases.push(alias(
        AliasKind::Field,
        "posts",
        ("title", "headline"),
        1234,
    ));
    let after = Snapshot {
        aliases,
        ..Default::default()
    };
    assert_eq!(made_at(&after, &change()).ok(), Some(1234));
}

#[test]
fn made_at_refuses_a_model_with_only_near_matches() {
    let after = Snapshot {
        aliases: decoys(),
        ..Default::default()
    };
    assert_eq!(
        made_at(&after, &change()),
        Err(ApiError::internal(
            "the data model after the rename has no alias for the old key"
        ))
    );
}
