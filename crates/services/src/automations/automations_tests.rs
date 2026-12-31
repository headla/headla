//! WebhookService with fake repositories: who may manage webhooks, what is refused, that the key is shown once and kept sealed, and the
//! signed test delivery against a receiver on this machine.

use crate::testing::{actions, grant, role, services};
use crate::Services;
use headla_core::automations::*;
use headla_core::*;
use headla_secrets::{Keyring, SecretBox};

pub(super) fn snap() -> Snapshot {
    let articles = Collection {
        collection: "articles".into(),
        ..Default::default()
    };
    Snapshot {
        collections: vec![articles],
        roles: vec![role("admin", true), role("watcher", false)],
        grants: vec![grant("watcher", "headla:webhooks", "select", "allow")],
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "watcher".into(),
        }],
        ..Default::default()
    }
}

pub(super) use crate::testing::watcher;

pub(super) fn admin() -> Caller {
    Caller {
        user: Some("a".into()),
        roles: vec!["admin".into(), AUTHENTICATED_ROLE.into()],
        superuser: true,
        ..watcher()
    }
}

pub(super) fn given(url: &str) -> WebhookPatch {
    WebhookPatch {
        name: Some("Rebuild the site".into()),
        url: Some(url.into()),
        collections: Some(vec!["articles".into()]),
        events: Some(vec!["created".into(), "updated".into()]),
        enabled: None,
    }
}

pub(super) fn field_of(e: ApiError) -> String {
    match e {
        ApiError::Invalid(list) => list[0].field.clone(),
        other => panic!("{other:?}"),
    }
}

async fn made(s: &Services) -> (Webhook, String) {
    let m = s
        .webhooks
        .create(&given("https://hooks.example.com/build"), &admin())
        .await;
    let m = m.expect("the webhook is made");
    (m.webhook, m.secret)
}

#[tokio::test]
async fn only_a_person_with_a_grant_manages_webhooks_and_a_watcher_can_only_look() {
    let (s, _f) = services(snap());
    let (hook, _) = made(&s).await;
    for (who, name) in [(Caller::anon(), "anon"), (watcher(), "watcher")] {
        let w = &s.webhooks;
        let write = [
            w.create(&given("https://hooks.example.com/x"), &who)
                .await
                .is_err(),
            w.update(&hook.id, &WebhookPatch::default(), &who)
                .await
                .is_err(),
            w.renew_secret(&hook.id, &who).await.is_err(),
            w.delete(&hook.id, &who).await.is_err(),
            w.send_test(&hook.id, &who).await.is_err(),
        ];
        assert_eq!(write, [true; 5], "{name} may not write");
    }
    assert!(s.webhooks.list(&Caller::anon()).await.is_err());
    assert_eq!(
        s.webhooks.list(&watcher()).await.map(|l| l.len()).ok(),
        Some(1)
    );
    assert!(s.webhooks.deliveries(&hook.id, &watcher()).await.is_ok());
}

#[tokio::test]
async fn the_key_is_shown_once_kept_sealed_and_never_written_to_the_activity_entry() {
    let (s, f) = services(snap());
    let (hook, secret) = made(&s).await;
    assert!(
        secret.starts_with("whsec_") && secret.len() > 30,
        "{secret}"
    );
    let stored = f
        .webhooks
        .hooks
        .lock()
        .map(|h| h[0].secret_enc.clone())
        .unwrap_or_default();
    assert_ne!(stored, secret, "the key is sealed in the store");
    let keys = Keyring::from(b"0123456789abcdef0123456789abcdef".to_vec());
    let opened = SecretBox::with_keys(&keys, crate::SECRET_PURPOSE_WEBHOOK)
        .open(&stored)
        .ok();
    assert_eq!(opened.as_deref(), Some(secret.as_str()));
    assert_eq!(actions(&f.log), [format!("create webhooks {}", hook.id)]);
    let entry = f
        .log
        .lock()
        .map(|l| format!("{:?}", l[0]))
        .unwrap_or_default();
    assert!(
        !entry.contains(&secret) && !entry.contains(&stored),
        "{entry}"
    );
    let listed = serde_json::to_string(&s.webhooks.list(&admin()).await.unwrap_or_default())
        .unwrap_or_default();
    assert!(
        !listed.contains(&secret) && !listed.contains("secret"),
        "{listed}"
    );
    assert_eq!(
        (hook.enabled, hook.collections, hook.events),
        (
            true,
            vec!["articles".to_string()],
            vec!["created".to_string(), "updated".to_string()]
        )
    );
}

#[tokio::test]
async fn an_address_that_is_not_https_events_that_are_missing_and_unknown_collections_are_refused_at_their_field(
) {
    let (s, f) = services(snap());
    let w = &s.webhooks;
    let plain = w
        .create(&given("http://hooks.example.com/x"), &admin())
        .await;
    assert_eq!(field_of(plain.expect_err("http to another machine")), "url");
    let mut none = given("https://hooks.example.com/x");
    none.events = Some(vec![]);
    assert_eq!(
        field_of(w.create(&none, &admin()).await.expect_err("no events")),
        "events"
    );
    let mut other = given("https://hooks.example.com/x");
    other.collections = Some(vec!["nothing".into()]);
    let unknown = w
        .create(&other, &admin())
        .await
        .expect_err("unknown collection");
    assert_eq!(field_of(unknown), "collections");
    assert_eq!(
        w.create(&WebhookPatch::default(), &admin())
            .await
            .map(|_| ())
            .map_err(field_of),
        Err("name".into())
    );
    assert!(actions(&f.log).is_empty(), "nothing was written");
}

#[tokio::test]
async fn a_webhook_is_changed_in_part_has_its_key_renewed_and_is_deleted() {
    let (s, f) = services(snap());
    let (hook, first) = made(&s).await;
    let off = WebhookPatch {
        enabled: Some(false),
        ..Default::default()
    };
    let after = s
        .webhooks
        .update(&hook.id, &off, &admin())
        .await
        .expect("updated");
    assert_eq!(
        (after.enabled, after.name.as_str()),
        (false, "Rebuild the site")
    );
    let renewed = s
        .webhooks
        .renew_secret(&hook.id, &admin())
        .await
        .expect("renewed");
    assert!(renewed.secret.starts_with("whsec_") && renewed.secret != first);
    assert!(s.webhooks.delete(&hook.id, &admin()).await.is_ok());
    let gone = s.webhooks.get(&hook.id, &admin()).await;
    assert!(matches!(gone, Err(ApiError::NotFound(_))));
    assert!(matches!(
        s.webhooks.delete(&hook.id, &admin()).await,
        Err(ApiError::NotFound(_))
    ));
    assert!(matches!(
        s.webhooks.update("nope", &off, &admin()).await,
        Err(ApiError::NotFound(_))
    ));
    let log = actions(&f.log);
    let expect =
        ["create", "update", "update", "delete"].map(|a| format!("{a} webhooks {}", hook.id));
    assert_eq!(log, expect);
}
