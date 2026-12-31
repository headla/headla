//! The rules of a webhook: name, address, events, collections, which events a webhook hears and the body that is sent.

use super::*;
use crate::ApiError;

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn refused_url(url: &str) -> String {
    match check_webhook_url(url) {
        Err(e) => e.to_string(),
        Ok(ok) => panic!("{url} was accepted as {ok}"),
    }
}

#[test]
fn a_name_is_trimmed_and_has_to_be_there_and_short() {
    assert_eq!(
        check_webhook_name("  Rebuild the site ").ok().as_deref(),
        Some("Rebuild the site")
    );
    assert!(check_webhook_name("   ").is_err());
    assert!(check_webhook_name(&"n".repeat(81)).is_err());
    assert!(check_webhook_name(&"n".repeat(80)).is_ok());
}

#[test]
fn an_address_is_https_and_http_is_only_for_this_machine() {
    for ok in [
        "https://hooks.example.com/build",
        "HTTPS://example.com:8443/a?b=c",
        "http://localhost:3000/hook",
        "http://127.0.0.1:9/h",
        "http://[::1]:9/h",
    ] {
        assert!(check_webhook_url(ok).is_ok(), "{ok}");
    }
    assert!(refused_url("http://hooks.example.com/build").contains("https://"));
    // The `#` ends the host, so what stands behind it does not make another machine this one.
    assert!(refused_url("http://hooks.example.com#@localhost").contains("https://"));
    assert!(refused_url("ftp://example.com/x").contains("https://"));
    assert!(refused_url("example.com/x").contains("https://"));
    assert!(refused_url("").contains("address"));
}

#[test]
fn an_address_has_no_credentials_no_spaces_and_no_address_that_leads_into_the_machine() {
    assert!(refused_url("https://user:secret@example.com/").contains("user name"));
    assert!(refused_url("https://example.com/a b").contains("spaces"));
    assert!(refused_url("https://example.com/\u{7}").contains("control"));
    assert!(refused_url("https:///path").contains("no host"));
    for bad in [
        "https://169.254.169.254/latest/meta-data",
        "https://0.0.0.0/",
        "https://[fe80::1]/",
        "https://224.0.0.1/",
        "https://100.100.100.200/",
        "https://[64:ff9b::a9fe:a9fe]/",
    ] {
        assert!(refused_url(bad).contains("can't be reached"), "{bad}");
    }
    let of = |length: usize| format!("{:a<length$}", "https://example.com/");
    assert_eq!(check_webhook_url(&of(2048)).ok(), Some(of(2048)));
    assert!(refused_url(&of(2049)).contains("at most 2048 characters"));
}

#[test]
fn the_events_are_known_ones_without_repeats_in_the_order_they_are_shown() {
    assert_eq!(
        check_webhook_events(&list(&["deleted", "created", "deleted"])).ok(),
        Some(list(&["created", "deleted"]))
    );
    assert!(check_webhook_events(&[]).is_err());
    let e = check_webhook_events(&list(&["created", "published"]))
        .err()
        .map(|e| e.to_string());
    assert!(e.is_some_and(|m| m.contains("published")));
}

#[test]
fn the_collections_are_keys_without_repeats_and_none_means_all() {
    assert_eq!(check_webhook_collections(&[]).ok(), Some(vec![]));
    assert_eq!(
        check_webhook_collections(&list(&["articles", " pages ", "articles"])).ok(),
        Some(list(&["articles", "pages"]))
    );
    assert!(check_webhook_collections(&list(&["Articles"])).is_err());
    assert!(check_webhook_collections(&list(&["a;drop"])).is_err());
    let of = |many: usize| check_webhook_collections(&vec!["a".to_string(); many]);
    assert_eq!(of(100).ok(), Some(list(&["a"])));
    let refused = of(101).err().map(|e| e.to_string());
    assert!(refused.is_some_and(|m| m.contains("At most 100 collections.")));
}

#[test]
fn a_webhook_hears_the_events_and_collections_it_lists() {
    let (events, only) = (list(&["created", "updated"]), list(&["articles"]));
    assert!(listens_to(&events, &only, "item.created", "articles"));
    assert!(listens_to(&events, &only, "item.updated", "articles"));
    assert!(
        !listens_to(&events, &only, "item.deleted", "articles"),
        "deleted is not listed"
    );
    assert!(
        !listens_to(&events, &only, "item.created", "pages"),
        "pages is not listed"
    );
    assert!(
        listens_to(&events, &[], "item.created", "pages"),
        "no collections: every collection"
    );
    assert!(
        !listens_to(&events, &[], "user.created", "pages"),
        "only item events"
    );
    assert_eq!(
        (item_event("created"), item_event("sent")),
        (Some("item.created"), None)
    );
    assert_eq!(webhook_event("item.deleted"), Some("deleted"));
}

#[test]
fn the_body_is_small_and_names_the_event_the_collection_the_item_and_the_time() {
    let what = Happened {
        event: "item.updated".into(),
        collection: Some("articles".into()),
        item: Some(crate::items::Key::Number(7)),
    };
    let body = delivery_value(&delivery_body(&what, "d-1", "2026-11-29T10:00:00Z"));
    assert_eq!(
        body,
        serde_json::json!({"event": "item.updated", "collection": "articles", "item": 7, "time": "2026-11-29T10:00:00Z", "delivery": "d-1"})
    );
    let test = Happened {
        event: TEST_EVENT.into(),
        collection: None,
        item: None,
    };
    let body = delivery_value(&delivery_body(&test, "d-2", "2026-11-29T10:00:00Z"));
    assert_eq!(
        (
            body["event"].as_str(),
            body["collection"].is_null(),
            body["item"].is_null()
        ),
        (Some("webhook.test"), true, true)
    );
}

#[test]
fn a_new_webhook_needs_a_name_an_address_and_events_and_gets_the_defaults() {
    let given = WebhookPatch {
        name: Some(" Site ".into()),
        url: Some("https://example.com/h".into()),
        events: Some(list(&["updated"])),
        ..Default::default()
    };
    let made = check_webhook_patch(&given, true).ok();
    assert_eq!(
        made,
        Some(WebhookPatch {
            name: Some("Site".into()),
            url: Some("https://example.com/h".into()),
            collections: Some(vec![]),
            events: Some(list(&["updated"])),
            enabled: Some(true),
        })
    );
    let field = |p: WebhookPatch| match check_webhook_patch(&p, true) {
        Err(ApiError::Invalid(list)) => list[0].field.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(field(WebhookPatch::default()), "name");
    assert_eq!(
        field(WebhookPatch {
            name: Some("a".into()),
            ..Default::default()
        }),
        "url"
    );
    let no_events = WebhookPatch {
        name: Some("a".into()),
        url: Some("https://e.com".into()),
        ..Default::default()
    };
    assert_eq!(field(no_events), "events");
}

#[test]
fn a_change_checks_only_what_it_names() {
    assert_eq!(
        check_webhook_patch(&WebhookPatch::default(), false).ok(),
        Some(WebhookPatch::default())
    );
    let off = WebhookPatch {
        enabled: Some(false),
        ..Default::default()
    };
    assert_eq!(check_webhook_patch(&off, false).ok(), Some(off));
    let bad = WebhookPatch {
        url: Some("http://example.com".into()),
        ..Default::default()
    };
    assert!(check_webhook_patch(&bad, false).is_err());
}
