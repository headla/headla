//! Decimals through the API (issue #253): a `decimal` (`float`) field is a PostgreSQL `numeric`, a value goes in as written (a number or
//! text) and is answered as text, so 19.99, 1234.50 and 0.1 + 0.2 style values come back exactly as typed, never as 19.98999999999999843681.
//! Filters, sorting, search and sums work on the exact values, and what is not a plain decimal is refused.

mod common;

use common::api::{as_admin, ok};
use common::{send, Services};
use headla_testkit::with_env;
use serde_json::{json, Value};

/// The services of `env` without the network, the administrator's token, and the collection `shop` made with it.
async fn shop_as_admin(env: &headla_testkit::Env) -> (Services, String) {
    let (s, admin) = as_admin(env).await;
    shop(&s, &admin).await;
    (s, admin)
}

/// A collection `shop` with a name and a price that is a `decimal`.
async fn shop(s: &Services, admin: &str) {
    // Number keys: this test reads items by their counter (1, 2, …) and in key order; a collection without an ID type gets random UUIDs (issue #286).
    let body = json!({"collection": "shop", "meta": {"id_type": "number"}, "fields": [
        {"field": "name", "type": "string"}, {"field": "price", "type": "decimal"}]});
    ok(s, "POST", "/collections", admin, body).await;
}

async fn add(s: &Services, admin: &str, name: &str, price: Value) -> Value {
    ok(
        s,
        "POST",
        "/items/shop",
        admin,
        json!({"name": name, "price": price}),
    )
    .await
}

fn prices(list: &Value) -> Vec<String> {
    list.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|i| i["price"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_decimal_comes_back_exactly_as_typed_whether_it_was_sent_as_a_number_or_as_text() {
    with_env(true, |env| async move {
        let (s, admin) = shop_as_admin(&env).await;
        let field = ok(&s, "GET", "/fields/shop/price", &admin, Value::Null).await;
        assert_eq!(field["type"], "float");
        for (given, answered) in [
            (json!(19.99), "19.99"),
            (json!("1234.50"), "1234.50"),
            (json!(13.37), "13.37"),
            (json!(360.99), "360.99"),
            (json!("0.30000000000000004"), "0.30000000000000004"),
            (json!(0.1), "0.1"),
            (json!(5), "5"),
            (json!(0.000001), "0.000001"),
            (json!("-7.10"), "-7.10"),
            // The body holds these digits as a JSON number (issue #2055).
            (json!(123_456_789_012_345.25), "123456789012345.25"),
            (json!(0.12345678901234577), "0.12345678901234577"),
            (
                json!("123456789012345678.123456789"),
                "123456789012345678.123456789",
            ),
        ] {
            let made = add(&s, &admin, "x", given.clone()).await;
            assert_eq!(made["price"], answered, "made from {given}");
            let id = made["id"].as_i64().unwrap_or(0);
            let read = ok(&s, "GET", &format!("/items/shop/{id}"), &admin, Value::Null).await;
            assert_eq!(read["price"], answered, "read back after {given}");
        }
        a_change_and_a_list_answer_the_exact_text(&s, &admin).await;
    })
    .await;
}

/// The first three items of the shop, made from 19.99, 1234.50 and 13.37: a change of the first one is answered as typed, and so is
/// each price of a list.
async fn a_change_and_a_list_answer_the_exact_text(s: &Services, admin: &str) {
    let price = json!({"price": "1234.50"});
    let changed = ok(s, "PATCH", "/items/shop/1", admin, price).await;
    assert_eq!(changed["price"], "1234.50");
    let uri = "/items/shop?fields=price&limit=3&sort=id";
    let list = ok(s, "GET", uri, admin, Value::Null).await;
    assert_eq!(prices(&list), ["1234.50", "1234.50", "13.37"]);
    let text = list.to_string();
    assert!(
        !text.contains("e+") && !text.contains("9999999"),
        "no float noise anywhere: {text}"
    );
}

#[tokio::test]
async fn what_is_not_a_plain_decimal_is_refused_and_nothing_is_written() {
    with_env(true, |env| async move {
        let (s, admin) = shop_as_admin(&env).await;
        for bad in [
            json!("cheap"),
            json!("1e3"),
            json!("1,5"),
            json!(true),
            json!("9".repeat(31)),
            json!([1.5]),
        ] {
            let a = send(
                &s,
                "POST",
                "/items/shop",
                Some(&admin),
                json!({"name": "x", "price": bad}),
            )
            .await;
            assert!(
                a.status == 400 || a.status == 422,
                "{bad}: {} {:?}",
                a.status,
                a.body
            );
            assert!(
                a.body.to_string().contains("decimal number"),
                "{bad}: {:?}",
                a.body
            );
        }
        let all = ok(&s, "GET", "/items/shop?count=all", &admin, Value::Null).await;
        assert_eq!(all.as_array().map(Vec::len), Some(0));
    })
    .await;
}

#[tokio::test]
async fn filters_sorting_search_and_sums_work_on_the_exact_values() {
    with_env(true, |env| async move {
        let (s, admin) = shop_as_admin(&env).await;
        for (name, price) in [
            ("a", "19.99"),
            ("b", "0.1"),
            ("c", "0.2"),
            ("d", "1234.50"),
            ("e", "19.990"),
        ] {
            add(&s, &admin, name, json!(price)).await;
        }
        let list = |q: &str| {
            let uri = format!("/items/shop?fields=price&{q}");
            let (s, admin) = (s.clone(), admin.clone());
            async move { prices(&ok(&s, "GET", &uri, &admin, Value::Null).await) }
        };
        assert_eq!(
            list("filter[price][_eq]=19.99&sort=id").await,
            ["19.99", "19.990"]
        );
        assert_eq!(list("filter[price][_gt]=19.99").await, ["1234.50"]);
        assert_eq!(list("filter[price][_lt]=0.2").await, ["0.1"]);
        assert_eq!(
            list("filter[price][_between]=0.1,0.2&sort=price").await,
            ["0.1", "0.2"]
        );
        assert_eq!(list("sort=-price&limit=2").await, ["1234.50", "19.99"]);
        assert_eq!(list("search=0.1").await, ["0.1"]);
        assert_eq!(list("search=1234.5").await, ["1234.50"]);
        let sum = ok(
            &s,
            "GET",
            "/items/shop?filter[price][_lt]=1&aggregate[sum]=price",
            &admin,
            Value::Null,
        )
        .await;
        assert_eq!(
            sum[0]["sum"]["price"],
            json!(0.3),
            "0.1 + 0.2 is 0.3, as numbers and not as floats: {sum}"
        );
    })
    .await;
}

#[tokio::test]
async fn the_column_is_numeric_and_a_new_decimal_field_adds_a_numeric_column() {
    with_env(true, |env| async move {
        let (s, admin) = shop_as_admin(&env).await;
        let kind: String = sqlx::query_scalar(
            "SELECT data_type FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = 'shop' AND column_name = 'price'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or_default();
        assert_eq!(kind, "numeric");
        let preview = ok(&s, "POST", "/fields/shop?preview=true", &admin, json!({"field": "cost", "type": "float"})).await;
        assert_eq!(preview["sql"], json!(["ALTER TABLE \"shop\" ADD COLUMN \"cost\" numeric"]));
        a_column_made_before_is_exact_after_a_start(&env, &s, &admin).await;
    })
    .await;
}

/// Issue #266: the column of `shop.price` as it was made before decimals were exact (`double precision`) is `numeric` after the next
/// start, the API answers its values as text, and a value of more digits than a float holds is then kept.
async fn a_column_made_before_is_exact_after_a_start(
    env: &headla_testkit::Env,
    s: &Services,
    admin: &str,
) {
    add(s, admin, "old", json!("19.99")).await;
    sqlx::query("ALTER TABLE shop ALTER price TYPE double precision")
        .execute(&env.db.pool)
        .await
        .expect("the old column");
    env.start_again().await.expect("a start");
    add(s, admin, "new", json!("123456789012345678.123456789")).await;
    let list = ok(s, "GET", "/items/shop?sort=id", admin, Value::Null).await;
    assert_eq!(prices(&list), ["19.99", "123456789012345678.123456789"]);
}

/// The closest test is `a_number_for_a_decimal_is_not_a_change` (`calculated_fields.rs`, at its size limit): a price of two digits.
#[tokio::test]
async fn a_locked_number_refuses_a_change_of_its_last_digit() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let lock = json!({"rules": [{"action": "readonly", "when": "true"}]});
        let body = json!({"collection": "shop", "meta": {"id_type": "number"}, "fields": [
            {"field": "name", "type": "string"}, {"field": "price", "type": "decimal", "meta": lock},
            {"field": "serial", "type": "integer", "meta": lock}]});
        ok(&s, "POST", "/collections", &admin, body).await;
        let (price, serial) = ("0.1234567890123456789", 10_000_000_000_000_001_i64);
        let item = json!({"name": "A", "price": price, "serial": serial});
        ok(&s, "POST", "/items/shop", &admin, item).await;

        let uri = "/items/shop/1";
        // The binary number nearest to the serial number, and that number as a text of more than 30 digits (issue #1910).
        let long = format!("{}10000000000000000", "0".repeat(20));
        for (field, other) in [
            ("price", json!("0.1234567890123456780")),
            ("serial", json!(1e16)),
            ("serial", json!(long)),
        ] {
            let refused = send(&s, "PATCH", uri, Some(&admin), json!({ field: other })).await;
            assert_eq!(refused.status, 400, "{:?}", refused.body);
            assert_eq!(refused.body["errors"][0]["field"], field);
        }
        let item = ok(&s, "GET", uri, &admin, Value::Null).await;
        assert_eq!((&item["price"], &item["serial"]), (&json!(price), &json!(serial)));

        // A new item has nothing locked: a number too large for the field is refused, and no other one is stored (issue #2015).
        let large = send(&s, "POST", "/items/shop", Some(&admin), json!({"serial": 1e40})).await;
        assert_eq!((large.status, &large.body["errors"][0]["field"]), (400, &json!("serial")));

        let same = json!({"name": "B", "price": price, "serial": serial.to_string()});
        let item = ok(&s, "PATCH", uri, &admin, same).await;
        assert_eq!((&item["name"], &item["price"]), (&json!("B"), &json!(price)));
    })
    .await;
}

// The closest test is `formulas_and_rules_are_enforced_by_the_server` (`calculated_fields.rs`), which is at its size limit; its values are
// short whole numbers.
#[tokio::test]
async fn a_formula_with_a_very_small_or_very_large_result_saves_the_item() {
    with_env(true, |env| async move {
        let (s, admin) = shop_as_admin(&env).await;
        let twice = json!({"field": "twice", "type": "decimal", "meta": {"formula": "price * 2"}});
        ok(&s, "POST", "/fields/shop", &admin, twice).await;
        // The formula works with binary numbers, so a long price is doubled to about 16 digits; the price itself keeps them all.
        for (price, twice) in [
            ("0.000001", "0.000002"),
            ("123456789012345678.123456789", "246913578024691360"),
        ] {
            let made = add(&s, &admin, "x", json!(price)).await;
            assert_eq!(
                (&made["price"], &made["twice"]),
                (&json!(price), &json!(twice))
            );
            let uri = format!("/items/shop/{}", made["id"]);
            let read = ok(&s, "GET", &uri, &admin, Value::Null).await;
            assert_eq!(
                (&read["price"], &read["twice"]),
                (&json!(price), &json!(twice))
            );
        }
    })
    .await;
}
