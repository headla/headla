//! The row loops the repositories share (issue #531, `repositories/shared/rows.rs`), seen through three repositories: rows
//! read as JSON come back as their types, an audited change and a plain change say whether they reached a row, and the
//! seeding numbers the collections from 1 in the order it is given.
//!
//! The closest test is `a_batch_returns_its_keys_and_a_write_that_reaches_no_row_fails_the_whole_batch` in `batch.rs`, the
//! other test of this crate that writes through a repository; it holds a table of items and is about item writes, while
//! these rows are API tokens, drafts and the collection order, so it cannot be extended. The services crate tests these
//! repositories against fakes, and the merge gate's mutation testing runs only the tests of the crate it mutates (here
//! `headla-db`).

mod common;

use common::config;
use headla_core::items::revisions::Kept;
use headla_core::users::theme::{Base, CustomTheme, ThemeChange};
use headla_core::*;
use headla_db::PgUserRepository;
use headla_db::{
    ApiTokenRepository, Db, PgApiTokenRepository, PgRevisionRepository, PgSettingsRepository,
    RevisionRepository, SettingsRepository, UserRepository,
};
use serde_json::{json, Value};

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "headla_api_tokens", "t1")
}

/// A database in a schema of its own with two collections Headla knows, `rows_a` and `rows_b`.
async fn database(schema: &str) -> Db {
    let (db, _, guard) = Db::connect(&config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let made = "INSERT INTO headla_collections (collection) VALUES ('rows_a'), ('rows_b');
        CREATE TABLE rows_a AS SELECT 1::bigint AS id";
    sqlx::raw_sql(made).execute(&db.pool).await.unwrap();
    db
}

/// A token stored and read back (a list, one by id), then revoked twice: what each step answered.
async fn token_steps(db: &Db) -> (Vec<String>, Option<String>, [bool; 2]) {
    let tokens = PgApiTokenRepository { db: db.clone() };
    let role: String = sqlx::query_scalar("SELECT id FROM headla_roles ORDER BY id LIMIT 1")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    let token = ApiToken {
        id: "t1".into(),
        name: "Import script".into(),
        role,
        prefix: "hdl_ab".into(),
        created: String::new(),
        expires: None,
        last_used: None,
        status: String::new(),
    };
    tokens
        .insert(&token, "digest-1", None, audit("create"))
        .await
        .unwrap();
    let listed = tokens
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    let got = tokens.get("t1").await.unwrap().map(|t| t.status);
    let first = tokens.revoke("t1", audit("revoke")).await.unwrap();
    let again = tokens.revoke("t1", audit("revoke")).await.unwrap();
    (listed, got, [first, again])
}

/// A draft saved three times, with what it holds after each save, then thrown away twice: whether each throw found one.
async fn draft_steps(db: &Db) -> [bool; 2] {
    let drafts = PgRevisionRepository { db: db.clone() };
    let item = Key::Number(1);
    // Each save, with the names of the fields that presets filled in, and the draft after it: a preset gives only what was never sent, and
    // those of an earlier save go (issue #1309).
    for (fields, presets, data, filled) in [
        (
            json!({"title": "x", "a": 1, "b": 1}),
            vec!["a", "b"],
            json!({"title": "x", "a": 1, "b": 1}),
            vec!["a", "b"],
        ),
        (
            json!({"a": 2, "title": "y", "c": 2}),
            vec!["title", "c"],
            json!({"title": "x", "a": 2, "c": 2}),
            vec!["c"],
        ),
        (
            json!({"title": "z", "a": 3}),
            vec!["a"],
            json!({"title": "z", "a": 2}),
            vec![],
        ),
    ] {
        let kept = Kept {
            fields,
            presets: presets.into_iter().map(String::from).collect(),
        };
        let saved = drafts.put_draft("rows_a", item, &kept, None).await;
        let saved = saved.unwrap();
        assert_eq!(
            (saved.data, saved.presets),
            (data, filled.into_iter().map(String::from).collect())
        );
    }
    let first = drafts.drop_draft("rows_a", item).await.unwrap();
    let again = drafts.drop_draft("rows_a", item).await.unwrap();
    [first, again]
}

/// A scheduled change keeps its fields and the names of those that presets filled in, and answers both when it is set and when it is due.
async fn schedule_steps(db: &Db) {
    let revisions = PgRevisionRepository { db: db.clone() };
    let kept = Kept {
        fields: json!({"title": "x", "a": 1}),
        presets: vec!["a".into()],
    };
    let plan = (0, "change", &kept, None);
    let set = revisions.add_schedule("rows_a", Key::Number(1), plan, None);
    let set = set.await.unwrap();
    let due = revisions.next_due(&[]).await.unwrap();
    let due = due.expect("the change is due");
    assert_eq!(revisions.next_due(&[due.id]).await, Ok(None));
    for s in [set, due] {
        assert_eq!((&s.changes, &s.presets), (&kept.fields, &kept.presets));
    }
}

/// The person `u1`, whose preferences the steps below save.
async fn person(db: &Db) {
    sqlx::query(
        "INSERT INTO headla_users (id, email, password_hash) VALUES ('u1', 'u1@example.com', 'x')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
}

/// Save the theme change `body` for `u1` (issue #1111, `set_preferences`): was it saved, and what reads back, as (choice, has colours).
async fn save_theme(db: &Db, body: Value) -> (bool, &'static str, bool) {
    let users = PgUserRepository { db: db.clone() };
    let change = ThemeChange::parse(&body).unwrap();
    let a = Audit::new(&Caller::system(None), "update", "users", "u1");
    let saved = users.set_preferences("u1", &change, a).await.is_ok();
    let p = users.preferences("u1").await.unwrap();
    (saved, p.choice.id(), p.custom.is_some())
}

/// Changes of the theme that each name the choice or the colours, one after another; the first one makes the row.
async fn theme_steps(db: &Db) -> Vec<(bool, &'static str, bool)> {
    let colours = CustomTheme::from_base(Base::Dark).export();
    let mut steps = vec![];
    for body in [
        json!({"theme": "dark"}),
        json!({"custom_theme": colours}),
        json!({"theme": "custom"}),
        json!({"custom_theme": null}),
        json!({"theme": "light"}),
        json!({"custom_theme": null}),
    ] {
        steps.push(save_theme(db, body).await);
    }
    steps
}

/// The same changes on a row that holds the choice "custom" with colours that no longer pass the checks (it reads as "system"): `bodies`
/// one after another, each with what reads back.
async fn weak_steps(db: &Db, bodies: &[Value]) -> Vec<(bool, &'static str, bool)> {
    let mut weak = CustomTheme::from_base(Base::Light).export();
    weak["colours"]["text"] = json!("#e0e0e0");
    sqlx::query("UPDATE headla_user_preferences SET theme = 'custom', custom_theme = $1 WHERE user_id = 'u1'")
        .bind(weak)
        .execute(&db.pool)
        .await
        .unwrap();
    let mut steps = vec![];
    for body in bodies {
        steps.push(save_theme(db, body.clone()).await);
    }
    steps
}

/// The size of the text and the font of a person (issue #269, `set_reading`): what a save stored reads back, a word left out stays,
/// and a request that changes nothing leaves the stored words as they are. The words read after each step.
async fn reading_steps(db: &Db) -> [(String, String); 3] {
    let users = || PgUserRepository { db: db.clone() };
    let save = |size: Option<&'static str>, font: Option<&'static str>| {
        let (users, a) = (
            users(),
            Audit::new(&Caller::system(None), "update", "users", "u1"),
        );
        async move { users.set_reading("u1", size, font, a).await.unwrap() }
    };
    let words = |r: headla_core::users::reading::Reading| (r.text_size, r.font);
    let first = words(save(Some("larger"), None).await);
    let stored = words(users().reading("u1").await.unwrap());
    assert_eq!(first, stored, "the answer is what is stored");
    let font = words(save(None, Some("atkinson")).await);
    let same = words(save(Some("larger"), Some("atkinson")).await);
    [stored, font, same]
}

#[tokio::test]
async fn shared_row_reads_and_changes_answer_what_they_did() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = database(&format!("headla_it_rows_{}", std::process::id())).await;
    let (listed, got, revoked) = token_steps(&db).await;
    let dropped = draft_steps(&db).await;
    schedule_steps(&db).await;
    person(&db).await;
    let reading = reading_steps(&db).await;
    let settings = PgSettingsRepository { db: db.clone() };
    settings
        .finish_seed(&[], &[], &["rows_b", "rows_a"], &[])
        .await
        .unwrap();
    let order: Vec<(String, i32)> = sqlx::query_as(
        "SELECT collection, sort FROM headla_collections WHERE collection LIKE 'rows_%' ORDER BY collection",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    db.drop_schema().await;

    assert_eq!(
        listed,
        vec!["Import script".to_string()],
        "the list reads each row"
    );
    assert_eq!(got, Some("active".to_string()), "one row reads as a token");
    assert_eq!(revoked, [true, false], "a second revoke reaches no row");
    assert_eq!(dropped, [true, false], "a second throw finds no draft");
    let w = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        reading,
        [
            w("larger", "default"),
            w("larger", "atkinson"),
            w("larger", "atkinson")
        ],
        "a save is stored, a word left out stays, the same words again change nothing"
    );
    assert_eq!(
        order,
        vec![("rows_a".to_string(), 2), ("rows_b".to_string(), 1)],
        "the collections are numbered from 1 in the order given"
    );
}

// New: the closest test is the one above; it is at the length limit, and the weak colours need a row of their own.
#[tokio::test]
async fn a_theme_change_stores_what_it_names_and_never_brings_custom_back() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = database(&format!("headla_it_themes_{}", std::process::id())).await;
    person(&db).await;
    let themes = theme_steps(&db).await;
    let removed = json!({"custom_theme": null});
    let colours = json!({"custom_theme": CustomTheme::from_base(Base::Dark).export()});
    let removed_first = weak_steps(&db, &[removed, colours.clone()]).await;
    let replaced = weak_steps(&db, &[colours]).await;
    let chosen = weak_steps(&db, &[json!({"theme": "custom"}), json!({"theme": "dark"})]).await;
    db.drop_schema().await;

    assert_eq!(
        themes,
        [
            (true, "dark", false),
            (true, "dark", true),
            (true, "custom", true),
            (false, "custom", true),
            (true, "light", true),
            (true, "light", false)
        ],
        "a change stores what it names, and the choice custom never loses its colours"
    );
    let system = "a change that names no choice leaves the person on the system theme";
    assert_eq!(
        removed_first,
        [(true, "system", false), (true, "system", true)],
        "{system}"
    );
    assert_eq!(replaced, [(true, "system", true)], "{system}");
    assert_eq!(
        chosen,
        [(false, "system", false), (true, "dark", false)],
        "custom needs colours that pass the checks; another choice is saved"
    );
}
