//! Two projects and one place for the files (issue #1863): the second does not start, and nothing is removed; with a prefix of its own each
//! works beside the other. The closest tests are in `files.rs`: they run one project on each store, whose services are not started.

mod common;

use common::uploads::s3_choice;
use common::wait::{seen, until_async};
use headla::{jobs, start, Config, StartError, Started};
use headla_core::JobFilter;
use headla_jobs::RunConfig;
use headla_services::files::choice::StorageChoice;
use headla_services::files::drivers::{local::DIR, s3::ENDPOINT, s3::PREFIX};
use headla_services::files::owner::MARKER;
use headla_services::files::sweep::SweepFiles;
use headla_testkit::s3_server::{FakeS3, SECRET_KEY};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn no_database() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

/// The settings of the project `name`, with its files in the place `files`.
fn on(name: &str, files: &StorageChoice) -> Config {
    Config {
        files_storage: files.clone(),
        ..Config::for_check(std::process::id(), name, false).unwrap()
    }
}

async fn started(cfg: &Config) -> Started {
    start(cfg).await.unwrap_or_else(|e| panic!("{e}"))
}

async fn refused(cfg: &Config) -> String {
    match start(cfg).await {
        Err(StartError::Files(why)) => why,
        Err(other) => panic!("another refusal: {other}"),
        Ok(_) => panic!("started"),
    }
}

/// Bytes that no item of `s` names, as an upload that lost its item leaves them.
async fn stray(s: &Started) -> String {
    let key = headla_core::Key::random().to_string();
    let store = s.services.files.storage();
    store.put(&key, b"bytes".to_vec()).await.unwrap();
    key
}

async fn holds(s: &Started, key: &str) -> bool {
    let store = s.services.files.storage();
    store.get(key, u64::MAX).await.unwrap().is_some()
}

async fn id_of(s: &Started) -> String {
    s.repos.settings.project_id().await.unwrap()
}

async fn gone(all: impl IntoIterator<Item = Started>) {
    for s in all {
        s.discard().await;
    }
}

/// A folder that is removed at the end of its test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let name = format!("headla-owner-{}", headla_core::random_token());
        Folder(std::env::temp_dir().join(name))
    }
    fn choice(&self) -> StorageChoice {
        StorageChoice::default().with(DIR, &self.0.to_string_lossy())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn a_second_project_does_not_start_on_the_files_of_the_first() {
    if no_database() {
        return;
    }
    let (folder, bucket) = (Folder::new(), FakeS3::start().await.unwrap());
    for (n, (place, variable)) in [
        (folder.choice(), "HEADLA_FILES_DIR"),
        (s3_choice(&bucket, SECRET_KEY), "HEADLA_FILES_S3_PREFIX"),
    ]
    .into_iter()
    .enumerate()
    {
        let (a, b) = (format!("owner_a{n}"), format!("owner_b{n}"));
        let first = started(&on(&a, &place)).await;
        let key = stray(&first).await;
        let why = refused(&on(&b, &place)).await;
        for told in [variable, "headla files take-over", &id_of(&first).await] {
            assert!(why.contains(told), "{told}: {why}");
        }
        assert!(holds(&first, &key).await && holds(&first, MARKER).await);
        // The first one starts again, and its own sweep still works.
        let again = started(&on(&a, &place)).await;
        assert_eq!(again.services.files.sweep(Duration::ZERO).await, Ok(1));
        // The second starts in a place of its own; its schema is there from the refused start.
        let own = Folder::new();
        let second = started(&on(&b, &own.choice())).await;
        gone([first, second]).await;
    }
}

#[tokio::test]
async fn two_projects_with_two_prefixes_share_a_bucket_and_each_sweep_leaves_the_files_of_the_other(
) {
    if no_database() {
        return;
    }
    let bucket = FakeS3::start().await.unwrap();
    let place = s3_choice(&bucket, SECRET_KEY);
    // The second prefix lies below the first one: that has to be safe too.
    let first = started(&on("prefix_a", &place)).await;
    let second = started(&on("prefix_b", &place.with(PREFIX, "headla/two"))).await;
    let (a, b) = (stray(&first).await, stray(&second).await);
    let names = [
        format!("headla/{a}"),
        "headla/headla-project".to_string(),
        "headla/two/headla-project".to_string(),
        format!("headla/two/{b}"),
    ];
    let sorted = |mut names: Vec<String>| {
        names.sort();
        names
    };
    assert_eq!(bucket.keys(), sorted(names.to_vec()));
    assert_eq!(first.services.files.sweep(Duration::ZERO).await, Ok(1));
    assert_eq!(bucket.keys(), sorted(names[1..].to_vec()));
    let a = stray(&first).await;
    assert_eq!(second.services.files.sweep(Duration::ZERO).await, Ok(1));
    assert!(holds(&first, &a).await && !holds(&second, &b).await);
    gone([first, second]).await;
}

#[tokio::test]
async fn the_nightly_job_fails_with_the_reason_when_the_marker_is_gone() {
    if no_database() {
        return;
    }
    let folder = Folder::new();
    let s = started(&on("owner_job", &folder.choice())).await;
    let key = stray(&s).await;
    // The bytes are older than the grace period of the job.
    let old = std::time::SystemTime::now() - Duration::from_secs(7200);
    let file = std::fs::File::options()
        .write(true)
        .open(folder.0.join(&key));
    file.unwrap().set_modified(old).unwrap();
    std::fs::remove_file(folder.0.join(MARKER)).unwrap();
    jobs::queue(&s).enqueue(&SweepFiles).await.unwrap();
    let quick = RunConfig {
        poll: Duration::from_millis(200),
        ..RunConfig::default()
    };
    let workers = jobs::run_with(&s, jobs::registry(&s), vec![], &quick);
    let page = JobFilter {
        limit: 50,
        ..JobFilter::default()
    };
    let failed = until_async(30, || async {
        let (all, _) = s.repos.jobs.list(&page).await.unwrap();
        let job = all.into_iter().find(|j| j.name == "files.sweep");
        let error = job.and_then(|j| j.error).unwrap_or_default();
        seen(error.clone(), !error.is_empty())
    })
    .await;
    workers.stop().await;
    assert!(
        failed.contains("no file was removed") && failed.contains(MARKER),
        "{failed}"
    );
    assert!(holds(&s, &key).await);
    gone([s]).await;
}

/// A store that does not answer does not stop the start (Headla serves the rest), and its sweep fails. One that takes the connection and
/// then says nothing does not hold the start up for the 60 seconds of a request either: other servers wait for the same lock (issue #1961).
#[tokio::test]
async fn a_store_that_does_not_answer_at_the_start_loses_nothing() {
    if no_database() {
        return;
    }
    let bucket = FakeS3::start().await.unwrap();
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let held = format!("http://{}", silent.local_addr().unwrap());
    let place = |url| {
        on(
            "owner_down",
            &s3_choice(&bucket, SECRET_KEY).with(ENDPOINT, url),
        )
    };
    let soon = tokio::time::timeout(Duration::from_secs(40), start(&place(&held))).await;
    soon.expect("the start did not wait for the store").unwrap();
    let s = started(&place("http://127.0.0.1:1")).await;
    assert!(s.services.files.sweep(Duration::ZERO).await.is_err());
    gone([s]).await;
}

/// A new test: the others keep their files in a place that they remove themselves.
#[tokio::test]
async fn a_check_run_leaves_no_files_and_only_a_check_run_is_removed() {
    if no_database() {
        return;
    }
    let run = format!("owner_left_{}", std::process::id());
    let folder = headla::config::folder_of_a_check(&run).unwrap();
    let cfg = Config::for_check(std::process::id(), "owner_left", false).unwrap();
    let other = Config {
        pg_schema: Some(format!("headla_it_{run}")),
        ..cfg.clone()
    };
    for (cfg, left) in [(other, true), (cfg, false)] {
        let s = started(&cfg).await;
        let key = stray(&s).await;
        s.discard().await;
        assert_eq!(folder.join(&key).exists(), left);
        assert_eq!(folder.exists(), left);
        if left {
            std::fs::remove_dir_all(&folder).unwrap();
            s.db.drop_schema().await;
        }
    }
}

/// Run `headla` with `args` on the project in `schema`, with its files in `folder`: whether it succeeded and all it said.
fn command(args: &[&str], schema: &str, folder: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_headla"))
        .args(args)
        .env("DATABASE_URL", headla_testkit::database_url())
        .env("DB_SCHEMA", schema)
        .env("REDIS_URL", "redis://127.0.0.1:1")
        .env("HEADLA_FILES_DIR", folder)
        .env_remove("HEADLA_FILES_DRIVER")
        .output()
        .expect("the headla binary runs");
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.success(),
        String::from_utf8_lossy(&said).into_owned(),
    )
}

/// docs/backups.md: a copy of a project gets an id of its own, and then its copy of the files.
#[tokio::test]
async fn a_copy_gets_an_id_of_its_own_and_takes_its_files_over_by_command() {
    if no_database() {
        return;
    }
    let folder = Folder::new();
    let cfg = on("owner_copy", &folder.choice());
    let s = started(&cfg).await;
    let schema = cfg.pg_schema.clone().unwrap();
    let before = id_of(&s).await;
    let (ok, said) = command(&["project", "new-id"], &schema, &folder.0);
    let after = id_of(&s).await;
    assert!(
        ok && said.contains(&before) && said.contains(&after),
        "{said}"
    );
    assert_ne!(before, after);
    // The server that still runs sees the new id: it removes nothing from the place of the old one.
    assert!(s.services.files.sweep(Duration::ZERO).await.is_err());
    assert!(refused(&cfg).await.contains(&before));
    let (ok, said) = command(&["files", "take-over"], &schema, &folder.0);
    assert!(ok && said.contains(&before), "{said}");
    let (ok, said) = command(&["files", "take-over"], &schema, &folder.0);
    assert!(ok && said.contains("already"), "{said}");
    started(&cfg).await;
    assert_eq!(s.services.files.sweep(Duration::ZERO).await, Ok(0));
    let entries: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM headla_activity WHERE action = 'update' AND collection = 'settings'",
    )
    .fetch_one(&s.db.pool)
    .await
    .unwrap();
    assert_eq!(entries, 2);
    // A place that cannot be written is told, with a failure.
    let (ok, said) = command(&["files", "take-over"], &schema, &folder.0.join(MARKER));
    assert!(!ok && said.contains("nothing was finished"), "{said}");
    gone([s]).await;
}
