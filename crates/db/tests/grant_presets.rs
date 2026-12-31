//! The presets of a grant are stored with it and follow a renamed field (issue #1172); a deleted field leaves the grants
//! (issue #1458).
//!
//! The closest tests are `a_changed_column_list_keeps_the_presets_of_the_grant` and
//! `renames_keep_data_permissions_and_row_security_working` in `crates/services/tests`, another crate, whose tests the merge gate does not
//! run for a mutant of this one. `alias_time.rs` here renames a collection, and no test of this crate stores a grant.

mod common;

use common::config;
use headla_core::model::rename::{apply, Change};
use headla_core::model::{Collection, Field, FieldType};
use headla_core::{Audit, Caller, Grant, PresetSource, ANON_ROLE};
use headla_db::{
    Db, PgRoleRepository, PgSchemaRepository, PgSnapshotRepository, RoleRepository,
    SchemaRepository, SnapshotRepository,
};
use serde_json::{json, Value};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "grants", "articles")
}

/// The one grant of the project.
async fn stored(db: &Db) -> Option<Grant> {
    let snaps = PgSnapshotRepository { db: db.clone() };
    let mut grants = snaps.load().await.expect("the data model").grants;
    assert!(grants.len() < 2, "{grants:?}");
    grants.pop()
}

/// The rename of the field `title` of the articles, as the data model has it after.
async fn rename(db: &Db, repo: &PgSchemaRepository, new: &str) {
    let snaps = PgSnapshotRepository { db: db.clone() };
    let change = Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: new.into(),
    };
    let after = apply(&snaps.load().await.expect("the model"), &change, None, 0);
    repo.rename(&change, &after, None, audit("rename"))
        .await
        .expect("the rename");
}

/// The presets before and after of each logged change of a grant, oldest first (issue #1310).
async fn logged(db: &Db) -> Vec<(Option<Value>, Option<Value>)> {
    let sql = "SELECT before -> 'presets', after -> 'presets' FROM headla_activity
        WHERE collection = 'grants' AND action IN ('update', 'delete') ORDER BY id";
    let rows = sqlx::query_as(sql).fetch_all(&db.pool).await;
    rows.expect("the log")
}

/// A database in a schema of its own, whose name ends in `name`.
async fn database(name: &str) -> Db {
    let schema = format!("headla_it_presets_{name}_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    db
}

/// The articles, with a title and a status, and the repository that made them.
async fn articles(db: &Db) -> PgSchemaRepository {
    let model = PgSchemaRepository { db: db.clone() };
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("status", FieldType::String),
        ],
        ..Default::default()
    };
    let made = model.create_collection(&articles, audit("create")).await;
    made.expect("the collection");
    model
}

#[tokio::test]
async fn the_presets_of_a_grant_are_stored_and_follow_a_renamed_field() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = database("stored").await;
    let model = articles(&db).await;
    let roles = PgRoleRepository { db: db.clone() };
    let mut grant = Grant {
        columns: Some(vec!["title".into()]),
        presets: json!({"title": "New", "status": "draft"})
            .as_object()
            .cloned(),
        ..Grant::whole(ANON_ROLE, "articles", "insert", "allow")
    };
    let given = PresetSource::Given;
    let saved = roles.replace_grant(&grant, Some("allow"), given, audit("update"));
    grant.id = saved.await.expect("the grant").expect("its id");
    assert_eq!(stored(&db).await, Some(grant.clone()));
    rename(&db, &model, "headline").await;
    grant.columns = Some(vec!["headline".into()]);
    grant.presets = json!({"headline": "New", "status": "draft"})
        .as_object()
        .cloned();
    assert_eq!(stored(&db).await, Some(grant.clone()));
    // A changed grant is still the same one, so it keeps its place among the grants (issue #1309): for one field the lowest id counts.
    grant.columns = Some(vec!["status".into()]);
    grant.effect = "deny".into();
    let again = roles.replace_grant(&grant, Some("deny"), given, audit("update"));
    assert_eq!(again.await.expect("the change"), Some(grant.id));
    assert_eq!(stored(&db).await, Some(grant.clone()));
    // A removed grant takes its presets with it.
    let gone = roles
        .replace_grant(&grant, None, given, audit("delete"))
        .await;
    let left = stored(&db).await;
    let plain = Grant::whole(ANON_ROLE, "articles", "insert", "allow");
    let saved = roles.replace_grant(&plain, Some("allow"), given, audit("update"));
    saved.await.expect("a grant without presets");
    let log = logged(&db).await;
    db.drop_schema().await;
    assert_eq!((gone.expect("the removal"), left), (None, None));
    let none = Some(Value::Null);
    let of = |name: &str| Some(json!({name: "New", "status": "draft"}));
    let expected = [
        (none.clone(), of("title")),
        (of("headline"), of("headline")),
        (of("headline"), none),
        (None, None),
    ];
    assert_eq!(log, expected);
}

/// Save the public grant to add articles with `effect`, `presets` and where they come from; the presets it has then.
async fn save(db: &Db, effect: &str, presets: Value, source: PresetSource) -> Option<Value> {
    let grant = Grant {
        presets: presets.as_object().cloned(),
        ..Grant::whole(ANON_ROLE, "articles", "insert", effect)
    };
    let roles = PgRoleRepository { db: db.clone() };
    let saved = roles.replace_grant(&grant, Some(effect), source, audit("update"));
    saved.await.expect("the change");
    let now = stored(db).await.expect("the grant");
    assert_eq!(now.effect, effect);
    now.presets.map(Value::Object)
}

// Closest test: `the_presets_of_a_grant_are_stored_and_follow_a_renamed_field` above, whose changes all give the presets; it is near 60
// lines.
#[tokio::test]
async fn presets_that_are_not_mentioned_are_those_stored_when_the_grant_is_saved() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = database("kept").await;
    articles(&db).await;
    let (given, kept) = (PresetSource::Given, PresetSource::Stored);
    let draft = || json!({"status": "draft"});
    let none = || Value::Null;
    let mut got = vec![];
    for (effect, presets, source) in [
        ("allow", none(), kept),
        ("allow", draft(), given),
        ("allow", none(), kept),
        ("allow", none(), given),
        ("allow", draft(), given),
        // Only an allow has presets, and it takes none over from a deny.
        ("deny", none(), kept),
        ("deny", draft(), given),
        ("allow", none(), kept),
    ] {
        got.push(save(&db, effect, presets, source).await);
    }
    let log = logged(&db).await;
    // A grant that another request is adding at the same moment counts too: the save waits for it.
    let sql = "DELETE FROM headla_grants";
    sqlx::query(sql).execute(&db.pool).await.expect("no grant");
    let mut other = db.pool.begin().await.expect("a transaction");
    let sql = "INSERT INTO headla_grants (role_id, collection, privilege, presets) VALUES ($1, 'articles', 'insert', $2)";
    let add = sqlx::query(sql).bind(ANON_ROLE).bind(draft());
    add.execute(&mut *other).await.expect("the other grant");
    let waits = async {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        other.commit().await.expect("the other request");
    };
    let (raced, ()) = tokio::join!(save(&db, "allow", none(), kept), waits);
    db.drop_schema().await;
    let some = || Some(draft());
    let expected = [None, some(), some(), None, some(), None, some(), None];
    assert_eq!(got, expected);
    let null = || Some(Value::Null);
    let noted = [
        (None, None),
        (null(), some()),
        (some(), some()),
        (some(), null()),
        (null(), some()),
        (some(), null()),
        (null(), some()),
        (some(), null()),
    ];
    assert_eq!(log, noted);
    assert_eq!(raced, some());
}

/// The grants by collection: the fields they are limited to, and their presets.
async fn limits(db: &Db) -> Vec<(String, Option<Vec<String>>, Option<Value>)> {
    let sql =
        "SELECT collection, columns, presets FROM headla_grants ORDER BY collection, privilege";
    let rows = sqlx::query_as(sql).fetch_all(&db.pool).await;
    rows.expect("the grants")
}

/// Store the public grant for `privilege` on `coll`, limited to `columns`, as it stands in the table.
async fn plant(db: &Db, coll: &str, privilege: &str, columns: Option<&[&str]>, presets: &Value) {
    let sql = "INSERT INTO headla_grants (role_id, collection, privilege, columns, presets)
        VALUES ($1, $2, $3, $4, NULLIF($5, 'null'::jsonb))";
    let add = sqlx::query(sql).bind(ANON_ROLE).bind(coll).bind(privilege);
    let add = add.bind(columns).bind(presets).execute(&db.pool).await;
    add.expect("the grant");
}

fn names(columns: &[&str]) -> Option<Vec<String>> {
    Some(columns.iter().map(|c| c.to_string()).collect())
}

// Closest test: `the_presets_of_a_grant_are_stored_and_follow_a_renamed_field` above, where the field stays; it is near 60 lines.
#[tokio::test]
async fn a_deleted_field_leaves_the_column_lists_and_the_presets() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = database("deleted").await;
    let model = articles(&db).await;
    let (both, none) = (json!({"title": "New", "status": "draft"}), Value::Null);
    let listed: &[&str] = &["title", "status"];
    plant(&db, "articles", "insert", Some(listed), &both).await;
    // A list without presets, presets without a list, and the same field names of another collection, which stay.
    plant(&db, "articles", "select", Some(&["title"]), &none).await;
    plant(&db, "articles", "update", None, &both).await;
    plant(&db, "pages", "insert", Some(listed), &both).await;
    let mut left = vec![];
    for field in ["title", "status"] {
        let gone = model.delete_field("articles", field, audit("delete"));
        gone.await.expect("the field is deleted");
        left.push(limits(&db).await);
    }
    db.drop_schema().await;
    let (articles, pages) = (|| "articles".to_string(), || "pages".to_string());
    let draft = || Some(json!({"status": "draft"}));
    let other = || (pages(), names(listed), Some(both.clone()));
    // A list that became empty is still a list: without one the grant would give every field (issue #1458).
    let expected = [
        vec![
            (articles(), names(&["status"]), draft()),
            (articles(), names(&[]), None),
            (articles(), None, draft()),
            other(),
        ],
        vec![
            (articles(), names(&[]), None),
            (articles(), names(&[]), None),
            (articles(), None, None),
            other(),
        ],
    ];
    assert_eq!(left, expected);
}
