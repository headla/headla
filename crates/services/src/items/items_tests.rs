//! ItemService with fake repositories: permissions, validation, column grants,
//! single items and the activity entries it asks for.

use crate::testing::{actions, grant, next_event, role, services, user};
use headla_core::*;
use serde_json::json;

fn snap() -> Snapshot {
    let mut title = Field::new("title", FieldType::String);
    title.required = true;
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![
            Field::primary_key(),
            title,
            Field::new("views", FieldType::Integer),
        ],
        ..Default::default()
    };
    let settings = Collection {
        collection: "site".into(),
        is_single: true,
        fields: vec![Field::primary_key(), Field::new("name", FieldType::String)],
        ..Default::default()
    };
    let mut limited = grant("writer", "articles", "update", "allow");
    limited.columns = Some(vec!["title".into()]);
    Snapshot {
        collections: vec![articles, settings],
        roles: vec![role("writer", false)],
        grants: vec![
            grant(ANON_ROLE, "articles", "select", "allow"),
            grant("writer", "articles", "insert", "allow"),
            limited,
        ],
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "writer".into(),
        }],
        ..Default::default()
    }
}

fn writer() -> Caller {
    Caller {
        user: Some("w".into()),
        roles: vec!["authenticated".into(), "writer".into()],
        superuser: false,
        ip: Some("10.0.0.9".into()),
        request: None,
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    }
}

#[tokio::test]
async fn creating_checks_permission_and_values_then_logs() {
    let (s, f) = services(snap());
    let anon = Caller::anon();
    let refused = s
        .items
        .create("articles", &json!({"title": "x"}), &anon)
        .await;
    assert!(matches!(refused, Err(ApiError::Forbidden)));
    let bad = s
        .items
        .create("articles", &json!({"title": "x", "nope": 1}), &writer())
        .await;
    assert!(matches!(bad, Err(ApiError::InvalidPayload(_))));
    let missing = s
        .items
        .create("articles", &json!({"views": 3}), &writer())
        .await;
    assert!(matches!(missing, Err(ApiError::Invalid(_))));
    let id = s
        .items
        .create(
            "articles",
            &json!({"title": "Hello", "views": "3"}),
            &writer(),
        )
        .await;
    assert_eq!(id.ok(), Some(Key::Number(1)));
    assert_eq!(actions(&f.log), vec!["create articles 1"]);
    let log = f.log.lock().map(|l| l[0].clone()).ok();
    assert_eq!(log.and_then(|a| a.ip), Some("10.0.0.9".into()));
    let _ = user("w", "w@example.com");
}

#[tokio::test]
async fn column_grants_refuse_other_columns_on_update() {
    let (s, _f) = services(snap());
    let _ = s
        .items
        .create("articles", &json!({"title": "Hello"}), &writer())
        .await;
    let views = s
        .items
        .update("articles", Key::Number(1), &json!({"views": 5}), &writer())
        .await;
    assert!(matches!(views, Err(ApiError::ForbiddenBecause(_))));
    assert!(s
        .items
        .update(
            "articles",
            Key::Number(1),
            &json!({"title": "Better"}),
            &writer()
        )
        .await
        .is_ok());
    // A row the repository did not change (missing, or hidden by a row policy) is not found.
    let gone = s
        .items
        .update(
            "articles",
            Key::Number(99),
            &json!({"title": "x"}),
            &writer(),
        )
        .await;
    assert!(matches!(gone, Err(ApiError::NotFound(_))));
}

#[tokio::test]
async fn single_item_collections_hold_one_item() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    // A list of two is one too many, and makes none of them; a list of none makes nothing.
    let two = [json!({"name": "A"}), json!({"name": "B"})];
    let both = s.items.create_many("site", &two, &sys).await;
    // No item is there yet, so the refusal does not say that one exists (issue #1648).
    let too_many =
        "This collection holds a single item, and the list has 2 new ones. Send one item.";
    assert_eq!(both, Err(ApiError::invalid_payload(too_many)));
    assert_eq!(s.items.makes_single("site").await.ok(), Some(true));
    let first = s
        .items
        .upsert_single("site", &json!({"name": "A"}), &sys)
        .await;
    let again = s
        .items
        .upsert_single("site", &json!({"name": "B"}), &sys)
        .await;
    assert_eq!(
        (first.ok(), again.ok()),
        (Some(Key::Number(1)), Some(Key::Number(1)))
    );
    assert_eq!(s.items.makes_single("site").await.ok(), Some(false));
    let second = s.items.create("site", &json!({"name": "C"}), &sys).await;
    let there = "This collection holds a single item, which already exists. Use PATCH.";
    assert_eq!(second, Err(ApiError::invalid_payload(there)));
    let listed = s.items.create_many("site", &two[..1], &sys).await;
    assert_eq!(listed, second.map(|id| vec![id]));
    assert_eq!(s.items.create_many("site", &[], &sys).await, Ok(vec![]));
    assert_eq!(actions(&f.log), vec!["create site 1", "update site 1"]);
    let read = s
        .items
        .get("site", Key::Number(1), &Query::default(), &sys)
        .await;
    assert_eq!(read.ok().map(|v| v["name"].clone()), Some(json!("B")));
}

#[tokio::test]
async fn reads_need_select_and_hide_missing_collections() {
    let (s, _f) = services(snap());
    assert!(s
        .items
        .list("articles", &Query::default(), &Caller::anon())
        .await
        .is_ok());
    let nope = s
        .items
        .list("site", &Query::default(), &Caller::anon())
        .await;
    assert!(matches!(nope, Err(ApiError::Forbidden)));
    let unknown = s
        .items
        .list("ghosts", &Query::default(), &Caller::system(None))
        .await;
    assert!(matches!(unknown, Err(ApiError::Forbidden)));
    assert!(matches!(
        s.items.delete("articles", Key::Number(1), &writer()).await,
        Err(ApiError::Forbidden)
    ));
}

#[tokio::test]
async fn a_missing_or_hidden_item_is_not_found_on_read_update_and_delete() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let read = s
        .items
        .get("articles", Key::Number(99), &Query::default(), &sys)
        .await;
    assert!(matches!(read, Err(ApiError::NotFound(_))));
    let del = s.items.delete("articles", Key::Number(99), &sys).await;
    assert!(matches!(del, Err(ApiError::NotFound(_))));
    let upd = s
        .items
        .update("articles", Key::Number(99), &json!({"title": "x"}), &sys)
        .await;
    assert!(matches!(upd, Err(ApiError::NotFound(_))));
    // A missing collection is still the permission answer.
    let ghost = s
        .items
        .get("ghosts", Key::Number(1), &Query::default(), &sys)
        .await;
    assert!(matches!(ghost, Err(ApiError::Forbidden)));
    // A store that fails while the reason is looked up is that failure, not a missing item (issue #734). The look-up loads no
    // access of its own: it uses the access the write was checked with (issue #813), so a failed load cannot happen there.
    f.items
        .fail_get
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let del = s.items.delete("articles", Key::Number(99), &sys).await;
    assert!(matches!(del, Err(ApiError::Internal(_))), "{del:?}");
    let upd = s
        .items
        .update("articles", Key::Number(99), &json!({"title": "x"}), &sys)
        .await;
    assert!(matches!(upd, Err(ApiError::Internal(_))), "{upd:?}");
}

#[tokio::test]
async fn committed_changes_are_announced_and_refused_ones_are_not() {
    let (s, _f) = services(snap());
    let mut events = s.ctx.events.subscribe();
    let w = writer();
    let id = s
        .items
        .create("articles", &json!({"title": "Hi"}), &w)
        .await
        .unwrap();
    s.items
        .update("articles", id, &json!({"title": "Hello"}), &w)
        .await
        .ok();
    // Refused: no grant to delete, and a missing item: nothing is announced.
    assert!(s.items.delete("articles", id, &w).await.is_err());
    assert!(s
        .items
        .update("articles", Key::Number(99), &json!({"title": "x"}), &w)
        .await
        .is_err());
    assert!(s
        .items
        .delete("articles", id, &Caller::system(None))
        .await
        .is_ok());
    let mut seen = vec![];
    for _ in 0..3 {
        if let Some(e) = next_event(&mut events).await {
            seen.push((
                e.name.clone(),
                Key::read_value(&e.data["id"]),
                e.user.clone(),
            ));
        }
    }
    assert_eq!(
        seen,
        vec![
            ("item.created".to_string(), Some(id), Some("w".to_string())),
            ("item.updated".to_string(), Some(id), Some("w".to_string())),
            ("item.deleted".to_string(), Some(id), None),
        ]
    );
}

/// Issue #1376. The closest test is `another_persons_object_looks_like_a_missing_one_to_a_person_on_every_route` (`crates/server`), which
/// needs PostgreSQL; no test here reads a key.
#[tokio::test]
async fn a_key_in_a_hidden_collection_is_refused_like_one_in_a_missing_collection() {
    let (s, _) = services(snap());
    for coll in ["site", "nowhere"] {
        for raw in ["7", "no-key"] {
            let refused = s.items.key(coll, raw, &writer()).await;
            assert_eq!(refused, Err(ApiError::Forbidden), "{coll}/{raw}");
        }
    }
    // One right to the collection is enough to be told that a key names nothing: the public reads, the writer adds and changes.
    for who in [Caller::anon(), writer(), Caller::system(None)] {
        let found = s.items.key("articles", "7", &who).await;
        assert_eq!(found, Ok(Key::Number(7)));
        let wrong = s.items.key("articles", "no-key", &who).await;
        assert_eq!(wrong, Err(super::item_not_found()));
    }
}
