//! A one-to-one through the API (issue #125): made in the editor's `POST /relations`, read and written from both sides, a second
//! link refused with a 409 problem that names the field, the delete rule in the field, and `POST /relations/convert` that
//! lists the items when a target is linked twice and adds the constraint when none is.

mod common;

use common::api::{collections, ok};
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn a_one_to_one_is_made_read_and_written_from_both_sides_and_a_second_link_is_a_409() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        collections(&s, &admin, &[("members", "name"), ("profiles", "bio")]).await;
        let body = json!({"kind": "o2o", "collection": "profiles", "related": "members", "field": "member",
                          "alias": "profile", "on_delete": "CASCADE"});
        let preview = ok(&s, "POST", "/relations?preview=true", &admin, body.clone()).await;
        assert!(preview["sql"][0].as_str().unwrap_or("").contains("UNIQUE"), "{preview}");
        ok(&s, "POST", "/relations", &admin, body).await;
        let key = ok(&s, "GET", "/fields/profiles/member", &admin, Value::Null).await;
        assert_eq!((key["type"].clone(), key["meta"]["kind"].clone()), (json!("integer"), json!(["o2o"])));
        assert_eq!(key["schema"]["on_delete"], "CASCADE");
        assert_eq!(key["schema"]["is_unique"], true);
        assert_eq!(key["meta"]["control"], "linked-item");
        let other = ok(&s, "GET", "/fields/members/profile", &admin, Value::Null).await;
        assert_eq!((other["type"].clone(), other["meta"]["kind"].clone()), (json!("alias"), json!(["o2o-inverse"])));
        // Both sides, in one request each.
        let ada = ok(&s, "POST", "/items/members", &admin, json!({"name": "Ada", "profile": {"bio": "ada"}})).await["id"].clone();
        let read = ok(&s, "GET", &format!("/items/members/{ada}?fields=name,profile.bio"), &admin, Value::Null).await;
        assert_eq!(read, json!({"name": "Ada", "profile": {"bio": "ada"}}));
        let read = ok(&s, "GET", "/items/profiles?fields=bio,member.name", &admin, Value::Null).await;
        assert_eq!(read, json!([{"bio": "ada", "member": {"name": "Ada"}}]));
        let bo = ok(&s, "POST", "/items/members", &admin, json!({"name": "Bo"})).await["id"].clone();
        // A second link: from the side with the key (the database), and from the other side.
        let twice = send(&s, "POST", "/items/profiles", Some(&admin), json!({"bio": "again", "member": ada})).await;
        assert_eq!((twice.status, twice.body["code"].clone()), (409, json!("DUPLICATE_VALUE")), "{:?}", twice.body);
        assert!(twice.body["detail"].as_str().unwrap_or("").contains("\"member\""), "{:?}", twice.body);
        let taken = send(&s, "PATCH", &format!("/items/members/{bo}"), Some(&admin), json!({"profile": 1})).await;
        assert_eq!((taken.status, taken.body["code"].clone()), (409, json!("STATE_CONFLICT")), "{:?}", taken.body);
        assert!(taken.body["detail"].as_str().unwrap_or("").contains("\"profile\""), "{:?}", taken.body);
        let text = twice.body.to_string().to_lowercase();
        assert!(!text.contains("violates") && !text.contains("constraint"), "no database text: {text}");
    })
    .await;
}

/// Two invoices of one order, a refusal for who may not change the schema, and the list of the items that share the order.
async fn refused_while_an_order_is_shared(
    s: &Services,
    (admin, editor): (&str, &str),
    convert: &Value,
) {
    let denied = send(
        s,
        "POST",
        "/relations/convert",
        Some(editor),
        convert.clone(),
    )
    .await;
    assert!([401, 403].contains(&denied.status), "{:?}", denied.body);
    let shared = send(
        s,
        "POST",
        "/relations/convert",
        Some(admin),
        convert.clone(),
    )
    .await;
    assert_eq!(
        (shared.status, shared.body["code"].clone()),
        (409, json!("STATE_CONFLICT")),
        "{:?}",
        shared.body
    );
    let detail = shared.body["detail"].as_str().unwrap_or("").to_string();
    assert!(detail.contains("order 1 is held by items 1, 2"), "{detail}");
    let bad = send(
        s,
        "POST",
        "/relations/convert",
        Some(admin),
        json!({"collection": "invoices"}),
    )
    .await;
    assert_eq!(bad.status, 400);
}

/// After the conversion: the field is a one-to-one, the other side reads the one invoice, and a second link is a 409.
async fn converted_and_enforced(s: &Services, admin: &str, convert: Value, order: Value) {
    let done = ok(s, "POST", "/relations/convert", admin, convert).await;
    assert_eq!(done["kind"], "o2o");
    let field = ok(s, "GET", "/fields/invoices/order", admin, Value::Null).await;
    assert_eq!(field["meta"]["kind"], json!(["o2o"]));
    let uri = format!("/items/orders/{order}?fields=invoice.label");
    assert_eq!(
        ok(s, "GET", &uri, admin, Value::Null).await,
        json!({"invoice": {"label": "one"}})
    );
    let again = send(
        s,
        "PATCH",
        "/items/invoices/2",
        Some(admin),
        json!({"order": order}),
    )
    .await;
    assert_eq!(again.status, 409, "{:?}", again.body);
}

#[tokio::test]
async fn a_many_to_one_is_converted_after_the_check_and_only_schema_editors_may() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        collections(&s, &admin, &[("orders", "number"), ("invoices", "label")]).await;
        let link =
            json!({"kind": "m2o", "collection": "invoices", "related": "orders", "field": "order"});
        ok(&s, "POST", "/relations", &admin, link).await;
        let order = ok(
            &s,
            "POST",
            "/items/orders",
            &admin,
            json!({"number": "A-1"}),
        )
        .await["id"]
            .clone();
        for label in ["one", "two"] {
            let body = json!({"label": label, "order": order});
            ok(&s, "POST", "/items/invoices", &admin, body).await;
        }
        let convert = json!({"collection": "invoices", "field": "order", "alias": "invoice"});
        refused_while_an_order_is_shared(&s, (&admin, &editor), &convert).await;
        ok(
            &s,
            "PATCH",
            "/items/invoices/2",
            &admin,
            json!({"order": null}),
        )
        .await;
        let sql = ok(
            &s,
            "POST",
            "/relations/convert?preview=true",
            &admin,
            convert.clone(),
        )
        .await;
        assert!(
            sql["sql"][0].as_str().unwrap_or("").contains("UNIQUE"),
            "{sql}"
        );
        converted_and_enforced(&s, &admin, convert, order).await;
    })
    .await;
}
