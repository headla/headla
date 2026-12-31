//! Renaming keys on a real database (issue #2): the table or column, the relations, grants, columns of grants and row policies follow
//! in one transaction, row-level security and the data keep working, the data model the database holds is the one the pure code
//! predicts, and a rename that fails halfway leaves everything as it was.

mod request_sql_common;

use headla_core::model::rename::{apply, Change};
use headla_core::{Caller, Snapshot};
use headla_services::RenameRequest;
use headla_testkit::{with_env, Env, AUTHOR_PW};
use request_sql_common::count_as;
use serde_json::{json, Value};

fn field(coll: &str, old: &str, new: &str) -> Change {
    Change::Field {
        collection: coll.into(),
        old: old.into(),
        new: new.into(),
    }
}

fn collection(old: &str, new: &str) -> Change {
    Change::Collection {
        old: old.into(),
        new: new.into(),
    }
}

/// The parts of the data model a rename changes, as JSON (aliases without their end: it is a moment of the clock).
fn shape(s: &Snapshot) -> Value {
    let aliases: Vec<Value> = s
        .aliases
        .iter()
        .map(|a| json!([a.kind, a.collection, a.old_key, a.new_key]))
        .collect();
    json!({
        "collections": s.collections,
        "grants": s.grants,
        "row_policies": s.row_policies,
        "aliases": aliases,
    })
}

/// After the renames: the data, the policies that name the renamed keys and the columns a grant lists all still work.
async fn still_works(env: &Env, author: &Caller) {
    let sys = Caller::system(None);
    // Data, the policies that name the renamed keys, and the column grants all still work.
    let all = "SELECT count(*) FROM posts";
    assert_eq!(count_as(env, &sys, all).await, Ok(6));
    assert_eq!(
        count_as(env, &Caller::anon(), all).await,
        Ok(3),
        "published only: the policy names `status` again"
    );
    assert_eq!(
        count_as(env, author, all).await,
        Ok(4),
        "published or own: through the renamed collection"
    );
    // Columns a grant lists are kept by the item service: the anonymous reader sees `full_name`, still not the email.
    let items = &env.services.items;
    let q = |f: &str| headla_core::Query {
        fields: vec![f.into()],
        ..Default::default()
    };
    let (named, _) = items
        .list("writers", &q("full_name"), &Caller::anon())
        .await
        .unwrap();
    assert!(
        named
            .as_array()
            .into_iter()
            .flatten()
            .all(|w| w.get("full_name").is_some_and(|n| !n.is_null())),
        "{named:?}"
    );
    let (seen, _) = items
        .list("writers", &q("*"), &Caller::anon())
        .await
        .unwrap();
    assert!(
        seen.as_array()
            .into_iter()
            .flatten()
            .all(|w| w.get("email").is_none() && w.get("name").is_none()),
        "{seen:?}"
    );
}

#[tokio::test]
async fn renames_keep_data_permissions_and_row_security_working() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let everything = "SELECT count(*) FROM articles";
        assert_eq!(count_as(&env, &Caller::anon(), everything).await, Ok(3));
        assert_eq!(count_as(&env, &author, everything).await, Ok(4));
        let schema = &env.services.schema;
        // The presets of a grant follow the keys of their fields too (issue #1172).
        sqlx::query("UPDATE headla_grants SET presets = '{\"status\": \"draft\", \"title\": \"New\"}' WHERE collection = 'articles'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let at_start = env.repos.snapshots.load().await.unwrap();
        let steps = [
            (field("articles", "status", "state"), 30),
            (collection("authors", "writers"), 30),
            (field("writers", "name", "full_name"), 0),
            (collection("articles", "posts"), 7),
            (field("posts", "state", "status"), 5),
        ];
        let mut expected = at_start.clone();
        for (change, days) in &steps {
            let done = schema
                .rename(change.clone(), RenameRequest { alias_days: *days }, &sys)
                .await;
            assert!(done.is_ok(), "{change:?}: {done:?}");
            expected = apply(&expected, change, (*days > 0).then_some(i64::MAX), 0);
        }
        let now = env.repos.snapshots.load().await.unwrap();
        assert_eq!(
            shape(&now),
            shape(&expected),
            "the database holds the model the pure code predicts"
        );
        still_works(&env, &author).await;
        let old = "SELECT count(*) FROM articles";
        assert!(
            count_as(&env, &sys, old).await.is_err(),
            "the old table is gone"
        );
        // The old keys that still work are on record, and the ones that ended at once are not.
        let aliases: Vec<_> = now.aliases.iter().map(|a| a.old_key.as_str()).collect();
        assert_eq!(
            aliases,
            vec!["authors", "articles", "state"],
            "`status` was taken back"
        );
        alias_time_comes_from_the_model(&env, &now).await;
    })
    .await;
}

/// The alias row stores the time the data model gives it, not a second clock in the database (issue #739): one more rename, made
/// at second 1234, reads back made at second 1234.
async fn alias_time_comes_from_the_model(env: &Env, before: &Snapshot) {
    let sys = Caller::system(None);
    let change = field("writers", "full_name", "name");
    let until = 4_000_000_000;
    let after = apply(before, &change, Some(until), 1234);
    let audit = headla_core::Audit::new(&sys, "rename", "fields", "writers.name");
    let done = env
        .repos
        .schema
        .rename(&change, &after, Some(until), audit)
        .await;
    assert!(done.is_ok(), "{done:?}");
    let read = env.repos.snapshots.load().await.unwrap();
    let alias = read.aliases.iter().find(|a| a.old_key == "full_name");
    assert_eq!(alias.map(|a| (a.created, a.expires)), Some((1234, until)));
}

#[tokio::test]
async fn a_rename_that_is_refused_changes_nothing() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        let before = shape(&env.repos.snapshots.load().await.unwrap());
        for change in [
            field("articles", "slug", "title"),
            field("articles", "slug", "Slug"),
            field("articles", "id", "key"),
            collection("articles", "authors"),
            collection("articles", "headla_x"),
        ] {
            let done = schema
                .rename(change.clone(), RenameRequest { alias_days: 30 }, &sys)
                .await;
            assert!(done.is_err(), "{change:?}");
        }
        assert_eq!(shape(&env.repos.snapshots.load().await.unwrap()), before);
        assert_eq!(
            count_as(&env, &sys, "SELECT count(slug) FROM articles").await,
            Ok(6)
        );
    })
    .await;
}

#[tokio::test]
async fn a_rename_that_fails_halfway_is_taken_back() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let before = env.repos.snapshots.load().await.unwrap();
        // The table is renamed first; the row that describes it then meets a row with that key: the whole change is dropped.
        sqlx::query("INSERT INTO headla_collections (collection, sort) VALUES ('taken', 99)")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let change = collection("articles", "taken");
        let after = apply(&before, &change, None, 0);
        let audit = headla_core::Audit::new(&sys, "update", "collections", "taken");
        let done = env
            .repos
            .schema
            .rename(&change, &after, Some(1), audit)
            .await;
        assert!(done.is_err());
        assert_eq!(
            count_as(&env, &sys, "SELECT count(*) FROM articles").await,
            Ok(6),
            "the table is back"
        );
        sqlx::query("DELETE FROM headla_collections WHERE collection = 'taken'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(
            shape(&env.repos.snapshots.load().await.unwrap()),
            shape(&before)
        );
        assert_eq!(
            count_as(&env, &Caller::anon(), "SELECT count(*) FROM articles").await,
            Ok(3),
            "row security is as it was"
        );
    })
    .await;
}
