//! A decimal keeps every digit in what Headla keeps of an item (issue #1855): its versions, its activity entries, a draft and a scheduled
//! change, for an item and for a file.
//!
//! Closest tests: `a_decimal_comes_back_exactly_as_typed_whether_it_was_sent_as_a_number_or_as_text` (`decimals.rs`) reads items only, and that
//! file has no room for these cases below 300 lines; `the_history_of_an_item_shows_each_change_and_a_version_is_put_back`
//! (`revisions_http.rs`, 291 lines) works on the demo articles, which have no decimal.

mod common;

use common::api::{as_admin, ok};
use common::uploads::{picture, upload, with_memory_store};
use common::{access_token, Services};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};

/// Decimals that a binary number changes: a zero at the end, one that is written with an exponent, more digits than fit.
const EXACT: [&str; 4] = [
    "1234.50",
    "0.000001",
    "123456789012345678.123456789",
    "0.1234567890123456789",
];

/// A collection `shop` with a name and a price; with `formula`, also a number worked out from the price, so a change is worked out from the stored item.
async fn shop(s: &Services, admin: &str, formula: bool) {
    let mut fields = vec![
        json!({"field": "name", "type": "string"}),
        json!({"field": "price", "type": "decimal"}),
    ];
    if formula {
        fields.push(
            json!({"field": "more", "type": "decimal", "meta": {"formula": "min(price, 2000) + 1", "readonly": true}}),
        );
    }
    let body = json!({"collection": "shop", "meta": {"id_type": "number"}, "fields": fields});
    ok(s, "POST", "/collections", admin, body).await;
}

/// Change the text field `field` of `item` and put version `first` back: the price is `price` in the versions, in the activity and in the
/// item after each step.
async fn kept_and_restored(s: &Services, admin: &str, (item, field): (&str, &str), price: &str) {
    let get = |uri: String| async move { ok(s, "GET", &uri, admin, Value::Null).await };
    ok(s, "PATCH", item, admin, json!({"price": price})).await;
    let first = get(format!("{item}/revisions")).await[0].clone();
    assert_eq!(first["data"]["price"], price, "{first}");
    assert_eq!(first["after"]["price"], price, "{first}");
    let (collection, id) = item[1..].rsplit_once('/').unwrap();
    let collection = collection.trim_start_matches("items/");
    let log = get(format!("/activity?collection={collection}&item={id}")).await;
    assert_eq!(log[0]["after"]["price"], price, "{log}");

    ok(s, "PATCH", item, admin, json!({field: "Other"})).await;
    assert_eq!(get(item.into()).await["price"], price);
    ok(s, "PATCH", item, admin, json!({"price": "7"})).await;
    let log = get(format!("/activity?collection={collection}&item={id}")).await;
    assert_eq!(log[0]["before"]["price"], price, "{log}");

    let version = &first["version"];
    let uri = format!("{item}/revisions/{version}");
    assert_eq!(get(uri.clone()).await["data"]["price"], price);
    let restored = ok(s, "POST", &format!("{uri}/restore"), admin, Value::Null).await;
    assert_eq!(restored["price"], price, "{restored}");
}

#[tokio::test]
async fn a_version_and_the_activity_of_an_item_keep_every_digit_and_a_restore_writes_them_back() {
    for formula in [false, true] {
        with_env(true, |env| async move {
            let (s, admin) = as_admin(&env).await;
            shop(&s, &admin, formula).await;
            ok(&s, "POST", "/items/shop", &admin, json!({"name": "A"})).await;
            for price in EXACT {
                kept_and_restored(&s, &admin, ("/items/shop/1", "name"), price).await;
            }
            if formula {
                let half = json!({"price": "1234.50"});
                let item = ok(&s, "PATCH", "/items/shop/1", &admin, half).await;
                assert_eq!(item["more"], "1235.5", "the formula reads the number");
            }
        })
        .await;
    }
}

#[tokio::test]
async fn a_version_of_a_file_keeps_every_digit_of_a_decimal_field() {
    with_env(true, |env| async move {
        let (s, _store) = with_memory_store(&env);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let field = json!({"field": "price", "type": "decimal"});
        ok(&s, "POST", "/fields/files", &admin, field).await;
        let up = upload(&s, &admin, "a.png", &picture()).await;
        let file = format!("/files/{}", up.json()["data"]["id"]);
        for price in EXACT {
            kept_and_restored(&s, &admin, (&file, "description"), price).await;
        }
    })
    .await;
}

/// The change that waits for `item` has come, and has run.
async fn run_the_schedule(env: &Env, s: &Services) {
    sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 minute'")
        .execute(&env.db.pool)
        .await
        .unwrap();
    assert_eq!(s.revisions.run_due().await.unwrap(), 1);
}

#[tokio::test]
async fn a_draft_and_a_scheduled_change_write_every_digit_of_a_decimal() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        shop(&s, &admin, false).await;
        let empty = json!({"name": "A", "price": "7"});
        ok(&s, "POST", "/items/shop", &admin, empty.clone()).await;
        let item = "/items/shop/1";
        for price in EXACT {
            let change = json!({"price": price});
            let (draft, publish) = (format!("{item}/draft"), format!("{item}/publish"));
            let saved = ok(&s, "PATCH", &draft, &admin, change.clone()).await;
            assert_eq!(saved["data"], change);
            let seen = json!({"version": saved["version"]});
            let live = ok(&s, "POST", &publish, &admin, seen).await;
            assert_eq!(live["price"], price);

            ok(&s, "PATCH", item, &admin, empty.clone()).await;
            let later =
                json!({"run_at": "2030-06-01T00:00:00Z", "action": "change", "changes": change});
            let set = ok(&s, "POST", &format!("{item}/schedules"), &admin, later).await;
            assert_eq!(set["changes"], change);
            run_the_schedule(&env, &s).await;
            let live = ok(&s, "GET", item, &admin, Value::Null).await;
            assert_eq!(live["price"], price);
        }
    })
    .await;
}
