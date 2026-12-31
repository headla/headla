//! A one-to-one against real PostgreSQL, the rules (issue #125): what deleting the target does by the rule the relation chose,
//! a required link, a many-to-one that becomes a one-to-one only when no target is linked twice, and the grants and
//! row-level security that apply to the linked item.

mod one_to_one_common;
mod revision_helpers;

use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiError, Caller, Key, Query};
use headla_testkit::{with_env, Env, EDITOR_PW};
use one_to_one_common::{collection, people, read};
use revision_helpers::{kept, make_due, saved_for_later};
use serde_json::json;

/// A member with a profile, in a world where the one-to-one has the rule `rule`.
async fn ada(env: &Env, rule: Option<&str>) -> Key {
    let sys = Caller::system(None);
    people(env, &sys, rule, false).await;
    let body = json!({"name": "Ada", "profile": {"bio": "ada"}});
    env.services
        .items
        .create("members", &body, &sys)
        .await
        .unwrap()
}

#[tokio::test]
async fn with_cascade_deleting_the_target_deletes_the_item_that_holds_the_link() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let id = ada(&env, Some("CASCADE")).await;
        let (items, revisions) = (&env.services.items, &env.services.revisions);
        let profile = Key::Number(1);
        saved_for_later(&env, "profiles", profile, json!({"bio": "waiting"})).await;
        assert_eq!(kept(&env, "profiles", profile).await, (1, 1, 1));
        items.delete("members", id, &sys).await.unwrap();
        let (left, _) = items
            .list("profiles", &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(left, json!([]), "the profile went with its member");
        // Issue #1852: what was kept of the profile went too, so a new one with its key starts afresh.
        assert_eq!(kept(&env, "profiles", profile).await, (0, 0, 0));
        let again = json!({"id": 1, "bio": "new"});
        let made = items.create("profiles", &again, &sys).await.unwrap();
        assert_eq!(made, profile);
        make_due(&env).await;
        assert_eq!(revisions.run_due().await.unwrap(), 0);
        let got = read(&env, "profiles", profile, "bio", &sys).await;
        assert_eq!(got, json!({"bio": "new"}));
        assert_eq!(kept(&env, "profiles", profile).await, (1, 0, 0));
    })
    .await;
}

#[tokio::test]
async fn with_restrict_a_linked_target_can_not_be_deleted_and_a_free_one_can() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let id = ada(&env, Some("RESTRICT")).await;
        let items = &env.services.items;
        match items.delete("members", id, &sys).await {
            Err(e @ ApiError::Conflict(_)) => {
                assert!(e.to_string().contains("still linked"), "{e}")
            }
            other => panic!("{other:?}"),
        }
        let bo = items
            .create("members", &json!({"name": "Bo"}), &sys)
            .await
            .unwrap();
        items.delete("members", bo, &sys).await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn by_default_deleting_the_target_sets_the_key_to_empty() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let id = ada(&env, None).await;
        env.services
            .items
            .delete("members", id, &sys)
            .await
            .unwrap();
        let got = read(&env, "profiles", Key::Number(1), "member,bio", &sys).await;
        assert_eq!(got, json!({"member": null, "bio": "ada"}));
    })
    .await;
}

#[tokio::test]
async fn a_required_one_to_one_needs_a_target_and_the_rule_has_to_allow_it() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        people(&env, &sys, Some("CASCADE"), true).await;
        let items = &env.services.items;
        let none = items
            .create("profiles", &json!({"bio": "orphan"}), &sys)
            .await;
        assert!(none.is_err(), "the column is NOT NULL: {none:?}");
        let ada = items
            .create("members", &json!({"name": "Ada"}), &sys)
            .await
            .unwrap();
        assert!(items
            .create("profiles", &json!({"bio": "ok", "member": ada}), &sys)
            .await
            .is_ok());
        let again = RelationRequest {
            junction_id_type: None,
            collection: "members".into(),
            related: "profiles".into(),
            field: Some("mirror".into()),
            on_delete: Some("CASCADE".into()),
            required: true,
            ..Default::default()
        };
        // `members` already has items, so a required field can not be added to it.
        let refused = env
            .services
            .schema
            .create_relation("o2o", &again, &sys)
            .await;
        assert!(
            matches!(refused, Err(ApiError::InvalidPayload(_))),
            "{refused:?}"
        );
        let set_null = RelationRequest {
            junction_id_type: None,
            on_delete: Some("SET NULL".into()),
            ..again
        };
        let refused = env
            .services
            .schema
            .create_relation("o2o", &set_null, &sys)
            .await;
        assert!(refused.is_err());
    })
    .await;
}

/// `orders` and `invoices`, with a many-to-one `invoices.order`.
async fn invoices(env: &Env, sys: &Caller) {
    let schema = &env.services.schema;
    for (name, field) in [("orders", "number"), ("invoices", "label")] {
        schema
            .create_collection(collection(name, field), sys)
            .await
            .unwrap();
    }
    let request = RelationRequest {
        junction_id_type: None,
        collection: "invoices".into(),
        related: "orders".into(),
        field: Some("order".into()),
        ..Default::default()
    };
    schema.create_relation("m2o", &request, sys).await.unwrap();
}

/// Three invoices: two of order 1, one of order 2. Turning the link into a one-to-one is refused with the two that share.
async fn shared_order_is_refused(env: &Env, sys: &Caller) -> (Key, Key) {
    invoices(env, sys).await;
    let items = &env.services.items;
    let order = items
        .create("orders", &json!({"number": "A-1"}), sys)
        .await
        .unwrap();
    let other = items
        .create("orders", &json!({"number": "A-2"}), sys)
        .await
        .unwrap();
    for (label, o) in [("one", order), ("two", order), ("three", other)] {
        items
            .create("invoices", &json!({"label": label, "order": o}), sys)
            .await
            .unwrap();
    }
    let refused = env
        .services
        .schema
        .convert_to_one_to_one(("invoices", "order"), Some("invoice"), sys)
        .await;
    match refused {
        Err(e @ ApiError::Conflict(_)) => {
            let text = e.to_string();
            assert!(text.contains("order 1 is held by items 1, 2"), "{text}");
            assert!(
                !text.contains("order 2"),
                "only targets linked twice are listed: {text}"
            );
        }
        other => panic!("{other:?}"),
    }
    (order, other)
}

#[tokio::test]
async fn a_many_to_one_becomes_a_one_to_one_only_when_no_target_is_linked_twice() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        let (order, other) = shared_order_is_refused(&env, &sys).await;
        let items = &env.services.items;
        let still = items
            .create("invoices", &json!({"label": "four", "order": other}), &sys)
            .await;
        assert!(still.is_ok(), "no constraint was added: {still:?}");
        // Clear the duplicates (items 2 and 4), then it works.
        for id in [Key::Number(2), Key::Number(4)] {
            items
                .update("invoices", id, &json!({"order": null}), &sys)
                .await
                .unwrap();
        }
        let schema = &env.services.schema;
        let preview = schema
            .preview_one_to_one(("invoices", "order"), Some("invoice"), &sys)
            .await
            .unwrap();
        assert!(preview[0].contains("UNIQUE"), "{preview:?}");
        schema
            .convert_to_one_to_one(("invoices", "order"), Some("invoice"), &sys)
            .await
            .unwrap();
        let again = items
            .create("invoices", &json!({"label": "five", "order": order}), &sys)
            .await;
        assert!(matches!(again, Err(ApiError::Duplicate(_))), "{again:?}");
        let got = read(&env, "orders", order, "invoice.label", &sys).await;
        assert_eq!(got, json!({"invoice": {"label": "one"}}));
        let twice = schema
            .convert_to_one_to_one(("invoices", "order"), None, &sys)
            .await;
        assert!(
            matches!(twice, Err(ApiError::InvalidPayload(_))),
            "it is not a many-to-one now"
        );
    })
    .await;
}

#[tokio::test]
async fn grants_and_row_level_security_apply_to_the_linked_item() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        people(&env, &sys, None, false).await;
        let items = &env.services.items;
        let roles = &env.services.roles;
        let ada = items.create("members", &json!({"name": "Ada", "profile": {"bio": "secret ada"}}), &sys).await.unwrap();
        let bo = items.create("members", &json!({"name": "Bo", "profile": {"bio": "public bo"}}), &sys).await.unwrap();
        roles.set_grant("editor", "members", "select", Some("allow"), None, &sys).await.unwrap();
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        assert_eq!(read(&env, "members", ada, "profile.bio", &editor).await, json!({"profile": null}), "no grant on profiles");
        roles.set_grant("editor", "profiles", "select", Some("allow"), None, &sys).await.unwrap();
        let hide = json!({"role": "editor", "collection": "profiles", "privilege": "select", "name": "no secrets",
                          "using": {"bio": {"_not_contains": "secret"}}});
        roles.save_row_policy(None, &hide, &sys).await.unwrap();
        assert_eq!(read(&env, "members", ada, "profile.bio", &editor).await, json!({"profile": null}), "the policy hides it");
        assert_eq!(read(&env, "members", bo, "profile.bio", &editor).await, json!({"profile": {"bio": "public bo"}}));
        let no_write = items.update("members", bo, &json!({"profile": {"id": 2, "bio": "x"}}), &editor).await;
        assert!(no_write.is_err(), "the editor can not update users or profiles: {no_write:?}");
    })
    .await;
}
