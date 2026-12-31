//! `HEADLA_OUTBOUND_HOSTS` through a whole start (issue #1499; OWASP ASVS 5.0.0 V13.2.4): a value that cannot be read stops it, and after
//! a start with a shorter list the webhook and the mail server that were saved before are not called any more, while the file store that
//! the operator named in its own variable works. A new file: the closest test, `a_query_limit_that_is_no_number_stops_the_start_and_a_number_is_used`
//! in `transport.rs`, also starts a server, but that file is near the limit of 300 lines.

use headla::pwned::{PwnedRange, DEFAULT_URL};
use headla::{start, Config, StartError, Started};
use headla_core::automations::WebhookPatch;
use headla_core::net::hosts::OutboundHosts;
use headla_core::{Caller, SettingsPatch};
use headla_mail::{MailError, Mode, OutgoingMail, SendMail};
use headla_services::auth::breach::RangeSource;
use headla_services::files::choice::StorageChoice;
use headla_testkit::range_service::RangeService;
use headla_testkit::receiver::Receiver;
use headla_testkit::s3_server::{FakeS3, ACCESS_KEY, BUCKET, SECRET_KEY};
use serde_json::json;

/// A project of its own whose files lie in `store`, and that may call the hosts of `list`.
fn config(store: &FakeS3, list: &str) -> Config {
    let read = |name: &str| {
        let value = match name {
            "HEADLA_FILES_DRIVER" => "s3",
            "HEADLA_FILES_S3_ENDPOINT" => store.base(),
            "HEADLA_FILES_S3_BUCKET" => BUCKET,
            "HEADLA_FILES_S3_ACCESS_KEY" => ACCESS_KEY,
            "HEADLA_FILES_S3_SECRET_KEY" => SECRET_KEY,
            _ => return None,
        };
        Some(value.to_string())
    };
    Config {
        files_storage: StorageChoice::collect(read, read),
        outbound_hosts: list.into(),
        mail: Mode::Smtp,
        pwned_url: DEFAULT_URL.into(),
        pwned_url_given: false,
        ..Config::for_check(std::process::id(), "outbound_hosts", false).unwrap()
    }
}

/// Send a test message with the saved mail settings.
async fn mail(s: &Started) -> Result<(), MailError> {
    let mail = OutgoingMail::new("ann@example.com", "test", &[("project", "Shop")]);
    let job = SendMail::seal(&mail, s.mailer.jobs_box(), "").unwrap();
    s.mailer.deliver(job).await
}

#[tokio::test]
async fn a_list_that_cannot_be_read_stops_the_start_by_name() {
    let store = FakeS3::start().await.unwrap();
    match start(&config(&store, "https://hooks.example.com")).await {
        Err(StartError::Edge(why)) => assert!(
            why.contains("HEADLA_OUTBOUND_HOSTS") && why.contains("https://hooks.example.com"),
            "{why}"
        ),
        Err(other) => panic!("another refusal: {other}"),
        Ok(_) => panic!("started"),
    }
}

/// Save a webhook to `receiver` and a mail server on this machine, which answers nothing.
async fn save_addresses(s: &Started, receiver: &Receiver) -> String {
    let hook = WebhookPatch {
        name: Some("Rebuild the site".into()),
        url: Some(receiver.url.clone()),
        events: Some(vec!["created".into()]),
        ..WebhookPatch::default()
    };
    let admin = Caller::system(None);
    let made = s.services.webhooks.create(&hook, &admin).await.unwrap();
    let smtp = json!({"smtp_host": "127.0.0.1", "smtp_port": 1, "smtp_security": "none", "mail_from": "team@example.com"});
    let smtp = SettingsPatch::from_json(&smtp).unwrap();
    s.services.settings.update(&smtp, &admin).await.unwrap();
    made.webhook.id
}

#[tokio::test]
async fn after_a_start_with_a_shorter_list_only_its_hosts_and_the_store_of_the_operator_are_called()
{
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let store = FakeS3::start().await.unwrap();
    let receiver = Receiver::start(&[], 204).await;
    let first = start(&config(&store, "")).await.unwrap();
    let hook = save_addresses(&first, &receiver).await;
    let down = mail(&first).await;
    assert!(matches!(down, Err(MailError::Unreachable(_))), "{down:?}");

    let second = start(&config(&store, "hooks.example.com")).await.unwrap();
    let admin = Caller::system(None);
    let sent = second.services.webhooks.send_test(&hook, &admin).await;
    let refused = mail(&second).await;
    let asked = second.services.ctx.breach.range("5BAA6").await;
    let files = second.services.files.storage();
    let kept = files.put("k1", b"text".to_vec()).await;
    second.db.drop_schema().await;

    let why = sent.unwrap().error.unwrap_or_default();
    assert!(why.contains("HEADLA_OUTBOUND_HOSTS"), "{why}");
    assert!(receiver.seen().is_empty());
    assert!(
        matches!(&refused, Err(MailError::Refused(why)) if why.contains("HEADLA_OUTBOUND_HOSTS")),
        "{refused:?}"
    );
    // The public service of the leaked passwords is no address of the operator, so it has to be listed.
    assert!(asked.is_err_and(|why| why.contains("HEADLA_OUTBOUND_HOSTS")));
    assert_eq!(kept, Ok(()));
    // The first start has marked the store as this project's (issue #1863).
    assert_eq!(store.keys(), ["headla/headla-project", "headla/k1"]);
}

/// Closest test: `the_client_sends_a_five_character_prefix_with_padding_and_returns_the_body` in `pwned.rs`, whose client may call every host.
#[tokio::test]
async fn a_breach_service_of_the_operator_needs_no_place_in_the_list() {
    let ok = axum::http::StatusCode::OK;
    let service = RangeService::start("0018A:3\r\n", ok).await.unwrap();
    let listed = OutboundHosts::parse("hooks.example.com").unwrap();
    let asked = async |pwned_url_given: bool| {
        let cfg = Config {
            pwned_url: service.url.clone(),
            pwned_url_given,
            ..Config::from_env().unwrap()
        };
        PwnedRange::of(&cfg, &listed).range("5BAA6").await
    };
    assert_eq!(asked(true).await.as_deref(), Ok("0018A:3\r\n"));
    assert!(asked(false).await.is_err());
    assert_eq!(service.asked().len(), 1);
}
