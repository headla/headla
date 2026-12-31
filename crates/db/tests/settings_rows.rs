//! The settings row (`repositories/settings`): what `update` writes, `get` reads back (issue #1513: the answer to the offer to require
//! two-factor sign-in for administrators is one of its columns).
//!
//! The closest test is `shared_row_reads_and_changes_answer_what_they_did` in `repository_rows.rs`, which only seeds through the
//! settings repository; that file is at the 300-line limit, and the merge gate's mutation testing runs only the tests of the crate it
//! mutates (here `headla-db`), so the `get` and `update` of the settings need a test of their own here. For the same reason the overlap of
//! two saves (issue #1889) is tested here too, beside `settings_saves.rs` of the services.
//!
//! A read beside a save (issue #1935) has a test of its own: the closest one, `two_saves_at_once_each_change_what_the_other_one_stored`,
//! holds the row, for which a read never waits, and reads only after both saves are done.

mod common;
#[path = "common/waiting.rs"]
mod waiting;

use common::config;
use headla_core::*;
use headla_db::{in_time, Db, PgSettingsRepository, Pools, SettingsRepository, Tx, REQUEST_LIMIT};
use sqlx::postgres::PgPoolOptions;
use waiting::until_waiting;

fn audit(action: &str) -> Audit {
    Audit::new(&Caller::system(None), action, "settings", "project")
}

/// The actions of the activity log, oldest first.
async fn logged(db: &Db) -> Vec<String> {
    let actions = sqlx::query_scalar("SELECT action FROM headla_activity ORDER BY id");
    actions.fetch_all(&db.pool).await.expect("the activity log")
}

/// Email settings of which none is a default.
fn mail_server() -> MailSettings {
    MailSettings {
        host: "mail.example.com".into(),
        port: 465,
        security: "tls".into(),
        username: "mailer".into(),
        password_enc: Some("sealed".into()),
        from: "team@example.com".into(),
    }
}

/// Settings of which none is a default and no two texts and no two numbers are alike, so a column that is read into another setting shows.
/// The switches are all on here; [`each_switch_alone`] tells them apart.
fn all_changed() -> Settings {
    Settings {
        project_name: "Shop".into(),
        default_language: "de".into(),
        default_time_zone: Some("Europe/Berlin".into()),
        signin_image_url: Some("/shop.webp".into()),
        signin_image_side: "left".into(),
        password_min_length: 20,
        check_breached_passwords: true,
        two_factor_offer_closed: true,
        session: SessionSettings {
            idle_hours: 5,
            absolute_days: 6,
            unremembered_hours: 7,
        },
        lock: LockSettings {
            failures: 8,
            minutes: 9,
        },
        mail: mail_server(),
        keep_camera_data: true,
    }
}

/// The settings with one switch on and the others off, for each switch in turn, so a switch that is stored or read as another one shows.
fn each_switch_alone() -> [Settings; 3] {
    [0, 1, 2].map(|on| Settings {
        check_breached_passwords: on == 0,
        two_factor_offer_closed: on == 1,
        keep_camera_data: on == 2,
        ..all_changed()
    })
}

/// What `get` answers after a save of each of `all`.
async fn saved_and_read(repo: &PgSettingsRepository, all: &[Settings]) -> Vec<Settings> {
    let mut read = Vec::new();
    for new in all {
        let save = |_: &Settings| Ok(Some((new.clone(), audit("switch"))));
        repo.update(&save).await.unwrap();
        read.push(repo.get().await.unwrap());
    }
    read
}

const GIVEN: &str = "11111111-2222-4333-8444-555555555555";

/// The project has an id from the start, which no change of the settings touches (issue #1863). Its id once it is replaced by [`GIVEN`], and how
/// many entries of the log tell of that.
async fn id_kept_and_replaced(db: &Db, repo: &PgSettingsRepository) -> (ApiResult<String>, i64) {
    let id = repo.project_id().await.unwrap();
    let parts: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12], "{id}");
    let audit = Audit::new(&Caller::system(None), "update", "settings", "id");
    repo.set_project_id(GIVEN, audit).await.unwrap();
    let told = "SELECT count(*) FROM headla_activity WHERE item = 'id'";
    let told = sqlx::query_scalar(told).fetch_one(&db.pool).await.unwrap();
    (repo.project_id().await, told)
}

#[tokio::test]
async fn what_the_settings_update_writes_the_settings_get_reads_back() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let (db, _, guard) = Db::connect(&config(&format!(
        "headla_it_settings_{}",
        std::process::id()
    )))
    .await
    .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSettingsRepository { db: db.clone() };
    let first = repo.get().await.unwrap();
    assert!(
        !first.two_factor_offer_closed,
        "a new project has the offer open"
    );
    assert!(
        !first.keep_camera_data,
        "a new project keeps no camera data (issue #1515)"
    );
    let changed = all_changed();
    let to_changed = |now: &Settings| {
        let new = (now != &changed).then(|| (changed.clone(), audit("update")));
        Ok(new)
    };
    let saved = repo.update(&to_changed).await.unwrap();
    assert_eq!(saved, (changed.clone(), true));
    let after = repo.get().await.unwrap();
    let again = repo.update(&to_changed).await.unwrap();
    assert_eq!(again, (changed.clone(), false), "nothing to write");
    let refused = repo.update(&|_| Err(ApiError::Forbidden)).await;
    assert_eq!(refused.err(), Some(ApiError::Forbidden));
    let log = logged(&db).await;
    let switches = saved_and_read(&repo, &each_switch_alone()).await;
    let new_id = id_kept_and_replaced(&db, &repo).await;
    let open = repo.ping().await;
    db.drop_schema().await;
    assert_eq!((open, repo.ping().await), (true, false), "until it closes");
    assert_eq!(log, ["update"], "only the save that changed something");
    assert_eq!(after, changed, "every field comes back as it was written");
    assert_eq!(switches, each_switch_alone(), "each switch is its own");
    assert_ne!(after, first);
    assert_eq!(new_id, (Ok(GIVEN.to_string()), 1));
}

#[tokio::test]
async fn two_saves_at_once_each_change_what_the_other_one_stored() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("settings_overlap").await;
    let repo = PgSettingsRepository { db: db.clone() };
    let mail = mail_server();
    let server = |now: &Settings| {
        let mail = mail.clone();
        Ok(Some((
            Settings {
                mail,
                ..now.clone()
            },
            audit("server"),
        )))
    };
    let name = |now: &Settings| {
        let project_name = "Shop".into();
        Ok(Some((
            Settings {
                project_name,
                ..now.clone()
            },
            audit("name"),
        )))
    };
    // Both saves wait for the row, so neither has written when the other one starts.
    let mut gate = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE")
        .execute(&mut *gate)
        .await
        .unwrap();
    let release = async {
        until_waiting(&mut gate, 2, || false).await;
        gate.commit().await.unwrap();
    };
    let (a, b, ()) = tokio::join!(repo.update(&server), repo.update(&name), release);
    assert!(a.unwrap().1 && b.unwrap().1, "both changed something");
    let now = repo.get().await.unwrap();
    let mut log = logged(&db).await;
    log.sort();
    db.drop_schema().await;
    assert_eq!(now.mail, mail);
    assert_eq!(now.project_name, "Shop");
    assert_eq!(log, ["name", "server"]);
}

/// The project of `db` over one connection, so a statement that ran before is prepared on the connection that runs it again.
fn over_one_connection(db: &Db) -> Db {
    let pool = in_time(PgPoolOptions::new(), REQUEST_LIMIT)
        .max_connections(1)
        .connect_lazy_with((*db.pool.connect_options()).clone());
    Db {
        pool: Pools {
            visitors: pool.clone(),
            sign_in: pool.clone(),
            others: pool,
        },
        ..db.clone()
    }
}

/// Keep every reader of the settings out until `tx` ends.
async fn lock_out(tx: &mut Tx) {
    sqlx::query("LOCK TABLE headla_settings IN ACCESS EXCLUSIVE MODE")
        .execute(&mut **tx)
        .await
        .expect("the lock of the settings");
}

/// The name of the project and its mail server, as a read of the settings answered that a save of both as `word` overtook: the read waits
/// for the gate and the save waits behind the read, so the save is done as soon as the first statement of the read is.
async fn read_beside_a_save(db: &Db, one: &Db, word: String) -> (String, String) {
    let mut gate = db.begin().await.unwrap();
    lock_out(&mut gate).await;
    let mut save = db.begin().await.unwrap();
    let reader = PgSettingsRepository { db: one.clone() };
    let read = tokio::spawn(async move { reader.get().await });
    until_waiting(&mut gate, 1, || false).await;
    let save = tokio::spawn(async move {
        lock_out(&mut save).await;
        let change = "UPDATE headla_settings SET project_name = $1, smtp_host = $1";
        let change = sqlx::query(change).bind(word).execute(&mut *save).await;
        change.expect("the save");
        save.commit().await.expect("the save is stored");
    });
    until_waiting(&mut gate, 2, || false).await;
    gate.commit().await.unwrap();
    let read = read.await.unwrap().unwrap();
    save.await.unwrap();
    (read.project_name, read.mail.host)
}

#[tokio::test]
async fn a_read_beside_a_save_never_mixes_the_settings_of_before_and_after() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("settings_moment").await;
    let one = over_one_connection(&db);
    // Every round after the first finds the statements prepared and one word in both settings. A table made elsewhere at that moment has
    // PostgreSQL plan a statement again behind the save; the read is then all new, which is right too but proves nothing, so there are more rounds.
    let mut read = Vec::new();
    for round in 0..6 {
        read.push(read_beside_a_save(&db, &one, format!("Shop {round}")).await);
    }
    db.drop_schema().await;
    for (name, host) in &read[1..] {
        assert_eq!(name, host, "one save stored both: {read:?}");
    }
}
