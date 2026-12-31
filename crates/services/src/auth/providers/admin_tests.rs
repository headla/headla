//! Who may read and change the settings of the sign-in providers, and when a provider can be turned on (service level, fake
//! repositories).
//!
//! Closest existing test: `only_administrators_change_providers_and_no_superuser_role_is_given_at_sign_up` in
//! `crates/server/tests/provider_factors.rs`; it goes through the API with a person who holds no grant, while these need grants with
//! column lists (issue #1140).

use super::admin::ProviderChange;
use super::settings::check_hosts;
use crate::testing::{calling, grant, role, services, watcher};
use crate::Services;
use headla_core::net::hosts::OutboundHosts;
use headla_core::*;
use headla_db::ProviderRow;

/// Services where the watcher holds an `update` grant on the settings for each entry of `lists`, limited to it (none: the whole grant).
fn with_grants(lists: &[Option<&[&str]>]) -> Services {
    let limited = |columns: &Option<&[&str]>| {
        let mut g = grant("watcher", "headla:settings", "update", "allow");
        g.columns = columns.map(|c| c.iter().map(|f| f.to_string()).collect());
        g
    };
    services(Snapshot {
        roles: vec![role("watcher", false)],
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "watcher".into(),
        }],
        grants: lists.iter().map(limited).collect(),
        ..Default::default()
    })
    .0
}

/// The watcher as an administrator, who alone saves a provider (issue #1850).
fn administrator() -> Caller {
    Caller {
        superuser: true,
        ..watcher()
    }
}

fn complete() -> ProviderChange {
    ProviderChange {
        enabled: Some(true),
        client_id: Some("client-1".into()),
        client_secret: Some("secret-1".into()),
        issuer: Some("https://idp.example.com".into()),
        ..ProviderChange::default()
    }
}

#[tokio::test]
async fn a_grant_limited_to_some_settings_does_not_reach_the_providers() {
    // Every setting named is still a limit: no name of the list stands for the providers.
    for list in [&["project_name"][..], &FIELDS[..]] {
        let s = with_grants(&[Some(list)]);
        let read = s.auth.provider_settings(&watcher()).await;
        assert!(
            matches!(&read, Err(ApiError::ForbiddenBecause(m)) if m.contains("headla:settings")),
            "{read:?}"
        );
        let saved = s
            .auth
            .save_provider(&watcher(), "google", &complete())
            .await;
        assert!(
            matches!(saved, Err(ApiError::ForbiddenBecause(_))),
            "{saved:?}"
        );
        let kept = s.auth.provider_settings(&Caller::system(None)).await;
        let kept = kept.unwrap_or_default();
        assert_eq!(kept.len(), 4);
        assert!(kept
            .iter()
            .all(|p| !p.enabled && !p.secret_saved && p.client_id.is_empty()));
    }
    let none = with_grants(&[]);
    let refused = none.auth.provider_settings(&watcher()).await;
    assert_eq!(refused, Err(ApiError::Forbidden));
}

#[tokio::test]
async fn the_whole_grant_reads_the_providers_and_only_an_administrator_saves_one() {
    for lists in [&[None][..], &[Some(&["project_name"][..]), None]] {
        let s = with_grants(lists);
        let save = async |who: Caller, change: ProviderChange| {
            let saved = s.auth.save_provider(&who, "google", &change).await;
            saved.map(|p| (p.id, p.enabled, p.secret_saved))
        };
        let on = async || {
            let read = s.auth.provider_settings(&watcher()).await;
            let read = read.unwrap().into_iter();
            read.filter(|p| p.enabled).map(|p| p.id).collect::<Vec<_>>()
        };
        // Also a change that says nothing: the refusal does not depend on what is asked.
        for change in [complete(), ProviderChange::default()] {
            let refused = save(watcher(), change).await;
            assert_eq!(
                refused,
                Err(ApiError::ForbiddenBecause(
                    "Only an administrator can change the sign-in providers.".into()
                ))
            );
        }
        assert_eq!(on().await, Vec::<String>::new(), "nothing was saved");
        let saved = save(administrator(), complete()).await;
        assert_eq!(saved, Ok(("google".to_string(), true, true)));
        assert_eq!(on().await, ["google"]);
    }
}

/// Closest test: `the_whole_grant_reads_the_providers_and_only_an_administrator_saves_one`, which saves one good change; these are refused ones.
#[tokio::test]
async fn a_client_id_and_a_secret_that_are_too_long_are_refused_with_the_most() {
    let s = with_grants(&[None]);
    let save = |id: String, secret: String| {
        let change = ProviderChange {
            client_id: Some(id),
            client_secret: Some(secret),
            ..complete()
        };
        let (auth, who) = (&s.auth, administrator());
        async move { auth.save_provider(&who, "google", &change).await }
    };
    // The secret of a change that is refused is not in a log line either.
    let shown = format!("{:?}", complete());
    assert!(shown.contains("enabled: Some(true)") && !shown.contains("secret-1"));
    let (id, secret) = ("i".repeat(300), "s".repeat(1024));
    let saved = save(format!(" {id} "), secret.clone()).await;
    assert_eq!(saved.map(|p| p.client_id), Ok(id.clone()));
    for (sent, field, message) in [
        (
            (format!("{id}i"), secret.clone()),
            "client_id",
            "At most 300 characters.",
        ),
        (
            (id.clone(), format!("{secret}s")),
            "client_secret",
            "At most 1024 characters.",
        ),
        (
            ("a\u{7}b".into(), secret),
            "client_id",
            "That is not a client id.",
        ),
    ] {
        let refused = save(sent.0, sent.1).await.map(|p| p.id);
        assert_eq!(refused, Err(ApiError::field(field, message)));
    }
}

/// Closest test: `a_client_id_and_a_secret_that_are_too_long_are_refused_with_the_most`; there every host may be called.
#[tokio::test]
async fn a_provider_whose_host_is_not_listed_is_refused_at_its_address() {
    let save = async |list: &str, id: &str, change: ProviderChange| {
        let s = calling(&services(Snapshot::default()).1, list);
        let saved = s.auth.save_provider(&administrator(), id, &change).await;
        saved.map(|p| p.enabled).map_err(|e| {
            let fields = e.field_errors();
            assert!(fields[0].message.contains("operator"), "{fields:?}");
            fields[0].field.clone()
        })
    };
    let preset = || ProviderChange {
        issuer: None,
        ..complete()
    };
    let off = |issuer: &str| ProviderChange {
        issuer: Some(issuer.into()),
        ..ProviderChange::default()
    };
    let no = || Err("issuer".to_string());
    assert_eq!(save("idp.example.com", "oidc", complete()).await, Ok(true));
    assert_eq!(save("example.com", "oidc", complete()).await, no());
    // Its own address of a provider counts too, once it is on.
    assert_eq!(save("idp.example.com", "google", preset()).await, no());
    // A provider that is off is checked for an address that is given, and for nothing else.
    assert_eq!(
        save("example.com", "oidc", off("https://evil.test")).await,
        no()
    );
    assert_eq!(save("example.com", "google", off("")).await, Ok(false));
}

/// Closest test: `a_provider_whose_host_is_not_listed_is_refused_at_its_address`, about the one address that is saved; these are the further
/// hosts of the providers Headla knows (the table in `docs/connections.md`), which no one types.
#[tokio::test]
async fn a_known_provider_is_turned_on_only_when_each_of_its_hosts_is_listed() {
    let save = async |list: &str, id: &str, issuer: Option<&str>| {
        let s = calling(&services(Snapshot::default()).1, list);
        let change = ProviderChange {
            issuer: issuer.map(str::to_string),
            ..complete()
        };
        let saved = s.auth.save_provider(&administrator(), id, &change).await;
        saved.map(|p| p.enabled)
    };
    for (id, issuer, hosts) in [
        (
            "google",
            "https://accounts.google.com/",
            &[
                "accounts.google.com",
                "oauth2.googleapis.com",
                "www.googleapis.com",
            ][..],
        ),
        (
            "microsoft",
            "https://login.microsoftonline.com/common/v2.0",
            &["login.microsoftonline.com"],
        ),
        (
            "github",
            "https://github.com",
            &["github.com", "api.github.com"],
        ),
    ] {
        // The provider's own address, left out or written in the form.
        for given in [None, Some(issuer)] {
            assert_eq!(save(&hosts.join(","), id, given).await, Ok(true), "{id}");
            for missing in hosts {
                let rest: Vec<&str> = hosts.iter().copied().filter(|h| h != missing).collect();
                let list = format!("other.example.com,{}", rest.join(","));
                let refused = save(list.trim_end_matches(','), id, given).await;
                let fields = refused.expect_err(missing).field_errors();
                assert_eq!(fields[0].field, "issuer");
                let named = format!("\"{missing}\"");
                assert!(fields[0].message.contains(&named), "{id}: {fields:?}");
            }
        }
        // Another address has nothing to do with the hosts of the known one.
        let own = save("idp.example.com", id, Some("https://idp.example.com")).await;
        assert_eq!(own, Ok(true), "{id}");
    }
}

/// Closest test: `a_provider_whose_host_is_not_listed_is_refused_at_its_address`, which saves each provider for the first time.
#[test]
fn a_provider_whose_host_was_taken_from_the_list_can_be_turned_off() {
    let Some(preset) = crate::auth::methods::shared()
        .get("oidc")
        .and_then(|m| m.preset())
    else {
        panic!("there is an OpenID provider");
    };
    let row = |enabled: bool, issuer: &str| ProviderRow {
        enabled,
        issuer: issuer.into(),
        ..ProviderRow::default()
    };
    let hosts = OutboundHosts::parse("example.com").unwrap();
    let ok = |b: &ProviderRow, r: &ProviderRow| check_hosts(&hosts, &preset, (Some(b), r)).is_ok();
    let old = "https://idp.example.com";
    assert!(ok(&row(true, old), &row(false, old)));
    assert!(!ok(&row(false, old), &row(true, old)));
    assert!(!ok(&row(false, old), &row(false, "https://evil.test")));
}
