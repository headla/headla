//! The demo seed with file limits that refuse its covers (issue #1379). A new test: the closest, `editor_creates_reads_updates_and_deletes`
//! (items.rs), reads items of a seeded project but seeds it with the default limits, so it cannot be extended to a refusing store.

use headla_core::files::Limits;
use headla_core::{Caller, Query};
use headla_services::files::storage::Memory;
use headla_services::NewUser;
use headla_testkit::{demo_passwords, with_env};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn the_demo_starts_without_covers_when_the_file_limits_refuse_pictures() {
    with_env(false, |env| async move {
        let limits = Limits {
            types: vec!["application/pdf".into()],
            ..Limits::default()
        };
        let s = env
            .offline_services()
            .with_files(Arc::new(Memory::default()), limits);
        let seeded = s.seed(&demo_passwords(), &|| {}).await;
        assert!(seeded.expect("the seed goes on"));
        let (articles, _) = s
            .items
            .list("articles", &Query::default(), &Caller::system(None))
            .await
            .unwrap();
        let articles = articles.as_array().unwrap();
        assert_eq!(articles.len(), 6, "{articles:?}");
        assert!(
            articles.iter().all(|a| a["cover"].is_null()),
            "{articles:?}"
        );
        assert!(!s.setup.needed().await.unwrap(), "the seed was finished");
    })
    .await;
}

/// The other half: with the default limits every article has its cover, which the library shows by its title (issue #1489 changed how the seed
/// makes the upload). The test above has a store that refuses them all.
#[tokio::test]
async fn the_covers_of_the_demo_are_in_the_library_under_their_titles() {
    with_env(true, |env| async move {
        let s = env.offline_services();
        let system = Caller::system(None);
        let all = s.items.list("files", &Query::default(), &system).await;
        let files = all.unwrap().0;
        let files = files.as_array().unwrap();
        for n in 1..=6 {
            let (title, name) = (format!("Cover {n}"), format!("cover-{n}.png"));
            let cover = files.iter().find(|f| f["title"] == title);
            assert_eq!(cover.unwrap()["filename"], name, "{files:?}");
        }
    })
    .await;
}

/// Issue #1690: the project counts as set up from its first account, the administrator, so that is the moment to show the logins: here the
/// next account fails. The closest test, `the_demo_starts_without_covers_when_the_file_limits_refuse_pictures`, has a seed that succeeds.
#[tokio::test]
async fn the_seed_tells_once_that_the_administrator_is_saved_also_when_the_next_account_fails() {
    with_env(false, |env| async move {
        let taken = NewUser {
            email: "editor@example.com".into(),
            password: "fixture-key-delta-6047".into(),
            first_name: "Erin".into(),
            last_name: "Other".into(),
            roles: vec![],
        };
        let users = &env.services.users;
        users.create(taken, &Caller::system(None)).await.unwrap();
        let told = AtomicUsize::new(0);
        let saved = || {
            told.fetch_add(1, Ordering::SeqCst);
        };
        let seeded = env.services.seed(&demo_passwords(), &saved).await;
        assert!(seeded.is_err(), "{seeded:?}");
        assert_eq!(told.into_inner(), 1);
        assert!(!env.services.setup.needed().await.unwrap());
    })
    .await;
}

/// Issue #1324: what the demo calls its settings is data, which the admin shows in its own language. The closest test,
/// `the_covers_of_the_demo_are_in_the_library_under_their_titles`, reads items; this one reads the collection itself.
#[tokio::test]
async fn the_demo_names_its_settings_and_one_and_several_of_them() {
    with_env(true, |env| async move {
        let collections = env.db.load_snapshot().await.unwrap().collections;
        let settings = collections.iter().find(|c| c.collection == "site_settings");
        let settings = settings.expect("the demo has settings");
        assert_eq!(settings.label.as_deref(), Some("Site settings"));
        assert_eq!(settings.singular.as_deref(), Some("Setting"));
        assert_eq!(settings.plural.as_deref(), Some("Settings"));
    })
    .await;
}
