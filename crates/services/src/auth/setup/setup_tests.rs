//! SetupService with fake repositories: the first superuser, the password
//! policy, and that setup closes for good.

use crate::auth::password_check::breach_tests::{listing, Pwned};
use crate::auth::Origin;
use crate::testing::{actions, services, services_with};
use headla_core::*;
use std::sync::{Arc, Mutex};

const EMAIL: &str = "Root@Example.com";
const PASSWORD: &str = "a long pass 123";

#[tokio::test]
async fn a_new_project_needs_setup_and_the_api_is_refused_until_it_is_done() {
    let (s, _f) = services(Snapshot::default());
    assert!(s.setup.needed().await.unwrap_or(false));
    assert_eq!(
        s.setup.require_done().await.err(),
        Some(ApiError::SetupRequired)
    );
    let done = s
        .setup
        .complete("Shop", EMAIL, PASSWORD, Origin::default(), false)
        .await;
    assert!(done.is_ok(), "{done:?}");
    assert!(!s.setup.needed().await.unwrap_or(true));
    assert!(s.setup.require_done().await.is_ok());
}

#[tokio::test]
async fn setup_makes_the_first_superuser_with_a_hashed_password() {
    let (s, f) = services(Snapshot::default());
    let from = Origin {
        ip: Some("7.7.7.7".into()),
        request: Some("req-9".into()),
        user_agent: Some("Agent/1.0".into()),
    };
    assert!(s
        .setup
        .complete("  Shop  ", EMAIL, PASSWORD, from, false)
        .await
        .is_ok());
    let made = f
        .setup
        .created
        .lock()
        .map(|c| c.clone())
        .unwrap_or_default();
    let (name, user) = &made[0];
    assert_eq!(name, "Shop");
    assert_eq!(user.email, "root@example.com");
    assert!(user.password_hash.starts_with("$argon2id$"));
    assert!(!user.password_hash.contains(PASSWORD));
    assert_eq!(actions(&f.log), vec!["create project setup"]);
    let log = f.log.lock().map(|l| l.clone()).unwrap_or_default();
    assert_eq!(log[0].ip.as_deref(), Some("7.7.7.7"));
    assert_eq!(log[0].agent.as_deref(), Some("Agent/1.0"));
    assert_eq!(log[0].request.as_deref(), Some("req-9"));
    assert_eq!(log[0].user.as_deref(), Some(user.id.as_str()));
}

#[tokio::test]
async fn setup_closes_once_a_superuser_exists() {
    let (s, f) = services(Snapshot::default());
    assert!(s
        .setup
        .complete("Shop", EMAIL, PASSWORD, Origin::default(), false)
        .await
        .is_ok());
    let again = s
        .setup
        .complete(
            "Other",
            "evil@example.com",
            "another pass 456",
            Origin::default(),
            false,
        )
        .await;
    assert_eq!(again.err(), Some(ApiError::SetupClosed));
    assert_eq!(f.setup.created.lock().map(|c| c.len()).unwrap_or(0), 1);
    // The repository itself also refuses a second superuser (two requests at once).
    let (s2, f2) = services(Snapshot::default());
    if let Ok(mut d) = f2.setup.done.lock() {
        *d = true;
    }
    let raced = s2
        .setup
        .complete("Shop", EMAIL, PASSWORD, Origin::default(), false)
        .await;
    assert_eq!(raced.err(), Some(ApiError::SetupClosed));
}

#[tokio::test]
async fn setup_checks_the_name_the_email_and_the_password_policy() {
    let (s, f) = services(Snapshot::default());
    let tries = [
        ("", EMAIL, PASSWORD, "project_name"),
        ("Shop", "nobody", PASSWORD, ""),
        ("Shop", EMAIL, "short1", "password"),
        ("Shop", EMAIL, "shop 2026 2026 2026", "password"),
        ("Shop", EMAIL, "passwordpassword", "password"),
    ];
    for (name, email, password, field) in tries {
        let r = s
            .setup
            .complete(name, email, password, Origin::default(), false)
            .await;
        let Some(e) = r.err() else {
            panic!("{name:?} {email:?} {password:?} was accepted");
        };
        assert_eq!(e.status(), 400, "{e}");
        if !field.is_empty() {
            assert_eq!(e.field_errors()[0].field, field);
        }
    }
    assert!(f
        .setup
        .created
        .lock()
        .map(|c| c.is_empty())
        .unwrap_or(false));
    assert!(
        s.setup.needed().await.unwrap_or(false),
        "a refused setup leaves it open"
    );
}

/// Setup with a range service that lists `PASSWORD` as breached; `on` is the answer of the setup page.
async fn setup_with_pwned(on: bool) -> (ApiResult<()>, crate::testing::Fakes, Arc<Pwned>) {
    let source = Arc::new(Pwned {
        body: Ok(listing(PASSWORD)),
        asked: Mutex::default(),
    });
    let (s, f) = services_with(Snapshot::default(), source.clone());
    let done = s
        .setup
        .complete("Shop", EMAIL, PASSWORD, Origin::default(), on)
        .await;
    (done, f, source)
}

// Closest test: `the_breach_check_is_off_by_default_and_then_nothing_leaves_the_server` (password_breach_tests.rs);
// it sets the switch through the settings service after the account exists, setup has no account and no settings yet.
#[tokio::test]
async fn setup_with_the_breach_switch_on_stores_it_and_checks_the_password_of_that_request() {
    let (done, f, source) = setup_with_pwned(true).await;
    let Some(e) = done.err() else {
        panic!("a breached password was accepted by a setup that asked for the check");
    };
    assert_eq!(e.status(), 400, "{e}");
    assert_eq!(e.field_errors()[0].field, "password");
    assert_eq!(source.asked.lock().map(|a| a.len()).unwrap_or(0), 1);
    assert_eq!(f.setup.breach.lock().map(|b| *b).unwrap_or(None), None);
    // A password that is not in the list passes, and the switch is stored.
    let clean = Arc::new(Pwned {
        body: Ok(String::new()),
        asked: Mutex::default(),
    });
    let (s, f) = services_with(Snapshot::default(), clean);
    let ok = s
        .setup
        .complete("Shop", EMAIL, PASSWORD, Origin::default(), true)
        .await;
    assert!(ok.is_ok(), "{ok:?}");
    assert_eq!(
        f.setup.breach.lock().map(|b| *b).unwrap_or(None),
        Some(true)
    );
}

// Closest test: `setup_makes_the_first_superuser_with_a_hashed_password` above; it checks what is stored, not the switch.
#[tokio::test]
async fn setup_without_the_breach_switch_leaves_it_off_and_sends_nothing() {
    let (done, f, source) = setup_with_pwned(false).await;
    assert!(done.is_ok(), "{done:?}");
    assert!(source.asked.lock().map(|a| a.is_empty()).unwrap_or(false));
    assert_eq!(
        f.setup.breach.lock().map(|b| *b).unwrap_or(None),
        Some(false)
    );
}
