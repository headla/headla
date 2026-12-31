//! Every write of the permissions takes the same turn as a rename and a rebuild of the policies (issue #501), so a rename never writes an
//! older condition back over the one saved meanwhile.
//!
//! The closest tests are those of `policy_rebuilds.rs`, which show the turn on the changes of the tables; with these the file would be
//! over the size limit, and they need a role and a row policy.

mod common;
#[path = "common/turn.rs"]
mod turn;
#[path = "common/waiting.rs"]
mod waiting;

use common::{another_process, config};
use headla_core::model::rename::{apply, Change};
use headla_core::model::{Field, FieldType};
use headla_core::{AccessPolicy, Grant, PresetSource, RowPolicy, Snapshot};
use headla_db::{
    rls::drop_policies, Db, PgRoleRepository, PgSchemaRepository, PgSettingsRepository,
    RoleRepository, SchemaRepository, SettingsRepository,
};
use serde_json::{json, Value};
use std::cell::OnceCell;
use tokio::sync::Notify;
use turn::{audit, collection, reviewer, shows, waited, Changed};
use waiting::until_waiting;

/// A project of its own with the collection `articles` (`title`, `note`), the role `r1`, the access policy `p1`, and one row policy of
/// the role on the articles, which shows those whose `rule` is true; and the id of that row policy.
async fn project(name: &str, rule: Value) -> (Db, PgRoleRepository, i64) {
    let schema = format!("headla_it_{name}_{}", std::process::id());
    let connected = Db::connect(&config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let mut articles = collection("articles");
    articles.fields.push(Field::new("note", FieldType::String));
    let schema = PgSchemaRepository { db: db.clone() };
    schema.create_collection(&articles, audit()).await.unwrap();
    let roles = reviewer(&db).await;
    let policy = AccessPolicy {
        id: "p1".into(),
        name: "Reviewing".into(),
        description: String::new(),
    };
    let stored = roles.insert_access_policy(&policy, audit()).await;
    stored.unwrap();
    let id = roles.save_row_policy(None, &shows(rule), audit()).await;
    (db, roles, id.unwrap())
}

/// The grant to read one field of a collection, for the role `r1`.
fn reads(collection: &str, field: &str) -> Grant {
    Grant {
        columns: Some(vec![field.into()]),
        ..Grant::whole("r1", collection, "select", "allow")
    }
}

fn skip() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

/// Every write of a grant or a row policy, those that go with a role or an access policy too, takes the same turn as a change of a
/// table, and before it holds anything: no two of them wait for each other.
#[tokio::test]
async fn a_change_of_the_permissions_waits_for_a_rebuild_and_holds_no_table_meanwhile() {
    if skip() {
        return;
    }
    let (db, roles, id) = project("permission_turn", json!({"id": {"_gt": 1}})).await;
    let settings = PgSettingsRepository { db: db.clone() };
    let grant = reads("articles", "title");
    let (rule, stored) = (shows(json!({"id": {"_gt": 2}})), PresetSource::Stored);
    let seeded = [RowPolicy {
        name: "Seeded".into(),
        ..rule.clone()
    }];
    let changes: Vec<(&str, Changed<'_>)> = vec![
        (
            "save a grant",
            Box::pin(async {
                let saved = roles.replace_grant(&grant, Some("allow"), stored, audit());
                saved.await.map(|_| ())
            }),
        ),
        (
            "save a row policy",
            Box::pin(async {
                let saved = roles.save_row_policy(Some(id), &rule, audit()).await;
                saved.map(|_| ())
            }),
        ),
        (
            "delete a row policy",
            Box::pin(async { roles.delete_row_policy(id, audit()).await.map(|_| ()) }),
        ),
        ("seed", settings.finish_seed(&[], &seeded, &[], &[])),
        (
            "delete an access policy",
            Box::pin(async { roles.delete_access_policy("p1", audit()).await.map(|_| ()) }),
        ),
        (
            "delete a role",
            Box::pin(async { roles.delete("r1", audit()).await.map(|_| ()) }),
        ),
    ];
    for (name, change) in changes {
        waited(&db, name, change).await;
    }
    db.drop_schema().await;
}

/// What the demo gives its roles is stored as given, and the row policy that was there stays. The closest test is the one above, which
/// seeds only to see that it waits.
#[tokio::test]
async fn the_seeding_of_the_demo_stores_its_grants_and_row_policies() {
    if skip() {
        return;
    }
    let (db, _, _) = project("seeded_access", json!({"id": {"_gt": 1}})).await;
    let settings = PgSettingsRepository { db: db.clone() };
    let before = settings.is_demo().await;
    let given = [reads("articles", "title")];
    let rule = [RowPolicy {
        name: "Seeded".into(),
        privilege: "update".into(),
        check_expr: Some(json!({"id": {"_lt": 9}})),
        ..shows(json!({"id": {"_gt": 2}}))
    }];
    let seeded = settings.finish_seed(&given, &rule, &["articles"], &[]);
    seeded.await.unwrap();
    let (now, demo) = (db.load_snapshot().await.unwrap(), settings.is_demo().await);
    db.drop_schema().await;
    assert_eq!((before, demo), (false, true));
    let grants = now.grants.iter().map(|g| {
        let whose = [&g.role_id, &g.collection, &g.privilege, &g.effect];
        (whose.map(String::as_str), g.columns.clone())
    });
    let title = Some(vec!["title".to_string()]);
    let wanted = [(["r1", "articles", "select", "allow"], title)];
    assert_eq!(grants.collect::<Vec<_>>(), wanted);
    let mut rules = now.row_policies;
    rules.iter_mut().for_each(|p| p.id = 0);
    let [seeded] = rule;
    assert_eq!(rules, [shows(json!({"id": {"_gt": 1}})), seeded]);
}

/// What is saved while the rename waits: the condition of the row policy, or a grant with its effect (None removes it).
enum Save {
    Rule(Value),
    Grant(Grant, Option<&'static str>),
}

async fn save(roles: &PgRoleRepository, id: i64, what: Save) -> Result<(), u16> {
    let saved = match what {
        Save::Rule(rule) => {
            let saved = roles.save_row_policy(Some(id), &shows(rule), audit()).await;
            saved.map(|_| ())
        }
        Save::Grant(grant, effect) => {
            let saved = roles.replace_grant(&grant, effect, PresetSource::Given, audit());
            saved.await.map(|_| ())
        }
    };
    saved.map_err(|e| e.status())
}

/// Makes the change `of` while a request still reads the articles, and saves `what` in another process once the rename waits for the
/// table: what the save answered, and the permissions that are stored at the end. The role may read the title before.
async fn during_a_rename(name: &str, of: Change, what: Save) -> (Result<(), u16>, Snapshot) {
    let (db, roles, id) = project(name, json!({"title": {"_neq": "wide"}})).await;
    let first = Save::Grant(reads("articles", "title"), Some("allow"));
    assert_eq!(save(&roles, id, first).await, Ok(()));
    let schema = PgSchemaRepository { db: db.clone() };
    let after = apply(&db.load_snapshot().await.unwrap(), &of, None, 0);
    let roles = PgRoleRepository {
        db: another_process(&db).await,
    };
    let mut reader = db.begin().await.unwrap();
    let read = sqlx::raw_sql("SELECT * FROM articles");
    read.execute(&mut *reader).await.unwrap();
    let (rename_waits, answer) = (Notify::new(), OnceCell::new());
    let saving = async {
        rename_waits.notified().await;
        answer.set(save(&roles, id, what).await).unwrap();
    };
    let reading = async {
        until_waiting(&mut reader, 1, || false).await;
        rename_waits.notify_one();
        // The save waits behind the rename, or it is already stored.
        until_waiting(&mut reader, 2, || answer.get().is_some()).await;
        reader.commit().await.unwrap();
    };
    let renaming = schema.rename(&of, &after, None, audit());
    let (renamed, (), ()) = tokio::join!(renaming, saving, reading);
    assert_eq!(renamed, Ok(()), "{name}");
    let kept = db.load_snapshot().await.unwrap();
    roles.db.pool.close().await;
    db.drop_schema().await;
    (answer.into_inner().unwrap(), kept)
}

/// The rename of the title of the articles.
fn title() -> Change {
    Change::Field {
        collection: "articles".into(),
        old: "title".into(),
        new: "headline".into(),
    }
}

/// The rename had read the wide condition, and wrote it back over the narrow one when it got the table.
#[tokio::test]
async fn a_row_policy_narrowed_while_a_rename_waits_for_the_table_stays_narrow() {
    if skip() {
        return;
    }
    let narrow = json!({"id": {"_eq": 7}});
    let (saved, kept) = during_a_rename("narrowed", title(), Save::Rule(narrow.clone())).await;
    assert_eq!(saved, Ok(()));
    assert_eq!(kept.row_policies[0].using_expr, Some(narrow));
}

/// The key was right when the change was asked for, and is gone when its turn comes: whoever asked hears it, and what is stored has the
/// new key.
#[tokio::test]
async fn a_permission_that_waited_for_the_rename_of_what_it_names_is_refused() {
    if skip() {
        return;
    }
    let posts = Change::Collection {
        old: "articles".into(),
        new: "posts".into(),
    };
    let wide = json!({"headline": {"_neq": "wide"}});
    let cases = [
        (
            "old_rule",
            title(),
            Save::Rule(json!({"title": {"_eq": "narrow"}})),
        ),
        (
            "old_column",
            title(),
            Save::Grant(reads("articles", "title"), Some("allow")),
        ),
    ];
    for (name, of, what) in cases {
        let (saved, kept) = during_a_rename(name, of, what).await;
        assert_eq!(saved, Err(400), "{name}");
        assert_eq!(
            kept.row_policies[0].using_expr,
            Some(wide.clone()),
            "{name}"
        );
        assert_eq!(
            kept.grants[0].columns,
            Some(vec!["headline".into()]),
            "{name}"
        );
    }
    let removed = Save::Grant(reads("articles", "title"), None);
    let (saved, kept) = during_a_rename("old_collection", posts, removed).await;
    assert_eq!(saved, Err(400));
    assert_eq!(kept.grants[0].collection, "posts");
}

/// The row policy was there when its change was asked for, and is gone when its turn comes, with its role or with its collection: the
/// change is refused like one of a missing id, and nothing comes back.
#[tokio::test]
async fn a_change_of_a_row_policy_deleted_while_it_waits_is_refused_like_a_missing_one() {
    if skip() {
        return;
    }
    for table in ["headla_roles", "headla_collections"] {
        let name = format!("gone_{table}");
        let (db, roles, id) = project(&name, json!({"id": {"_gt": 1}})).await;
        let mut deleting = db.begin().await.unwrap();
        drop_policies(&mut deleting).await.unwrap();
        let gone = format!("DELETE FROM {table}");
        let gone = sqlx::raw_sql(sqlx::AssertSqlSafe(gone));
        gone.execute(&mut *deleting).await.unwrap();
        let deleted = async {
            until_waiting(&mut deleting, 1, || false).await;
            deleting.commit().await.unwrap();
        };
        let change = Save::Rule(json!({"id": {"_gt": 2}}));
        let (saved, ()) = tokio::join!(save(&roles, id, change), deleted);
        let kept = db.load_snapshot().await.unwrap();
        db.drop_schema().await;
        assert_eq!(saved, Err(403), "{table}");
        assert_eq!(kept.row_policies, Vec::new(), "{table}");
    }
}
