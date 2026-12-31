//! A one-to-one over the fakes (issue #125): read from both sides as one item, written from both sides (link, make, change,
//! unlink), a target that another item holds refused with a conflict that names the field, and one transaction for it all.

use crate::items::one_to_one_world::world;
use crate::testing::grant;
use headla_core::*;
use serde_json::{json, Value};

fn anyone() -> Caller {
    Caller::system(None)
}

fn fields(list: &str) -> Query {
    Query {
        fields: list.split(',').map(String::from).collect(),
        ..Query::default()
    }
}

async fn profile_of(s: &crate::Services, user: Key) -> Value {
    let item = s
        .items
        .get("users", user, &fields("profile.bio"), &anyone())
        .await;
    item.map(|v| v["profile"].clone()).unwrap_or_default()
}

async fn user_of(s: &crate::Services, profile: Key) -> Value {
    let item = s
        .items
        .get("profiles", profile, &fields("user.name"), &anyone())
        .await;
    item.map(|v| v["user"].clone()).unwrap_or_default()
}

#[tokio::test]
async fn both_sides_read_the_one_linked_item_not_a_list() {
    let (s, _) = world(vec![]).await;
    assert_eq!(
        profile_of(&s, Key::Number(1)).await,
        json!({"bio": "ada bio"})
    );
    assert_eq!(
        profile_of(&s, Key::Number(2)).await,
        json!(null),
        "Bo has no profile"
    );
    assert_eq!(user_of(&s, Key::Number(1)).await, json!({"name": "Ada"}));
    assert_eq!(user_of(&s, Key::Number(2)).await, json!(null));
    let keys = s
        .items
        .get("users", Key::Number(1), &fields("profile"), &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(keys, json!({"profile": 1}), "a plain name gives the key");
    let none = s
        .items
        .get("users", Key::Number(2), &fields("profile"), &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(none, json!({"profile": null}));
    let star = s
        .items
        .get("users", Key::Number(1), &fields("*"), &anyone())
        .await
        .unwrap_or_default();
    assert!(
        star.get("profile").is_none(),
        "* does not read the other side"
    );
}

#[tokio::test]
async fn an_item_is_linked_from_either_side() {
    let (s, _) = world(vec![]).await;
    s.items
        .update("users", Key::Number(2), &json!({"profile": 2}), &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(
        user_of(&s, Key::Number(2)).await,
        json!({"name": "Bo"}),
        "linked from the side without the key"
    );
    s.items
        .update(
            "profiles",
            Key::Number(3),
            &json!({"user": null}),
            &anyone(),
        )
        .await
        .unwrap_or_default();
    s.items
        .update(
            "profiles",
            Key::Number(2),
            &json!({"user": null}),
            &anyone(),
        )
        .await
        .unwrap_or_default();
    assert_eq!(
        profile_of(&s, Key::Number(2)).await,
        json!(null),
        "unlinked from the side with the key"
    );
    let made = s
        .items
        .create("profiles", &json!({"bio": "new", "user": 2}), &anyone())
        .await
        .unwrap();
    assert_eq!(profile_of(&s, Key::Number(2)).await, json!({"bio": "new"}));
    assert_eq!(made, Key::Number(4));
}

#[tokio::test]
async fn a_target_that_another_item_holds_is_refused_from_the_side_without_the_key() {
    let (s, f) = world(vec![]).await;
    let before = f.items.rows.lock().map(|r| r.clone()).unwrap_or_default();
    let taken = s
        .items
        .update("users", Key::Number(2), &json!({"profile": 1}), &anyone())
        .await;
    assert!(
        matches!(&taken, Err(ApiError::Conflict(m)) if m.contains("\"profile\"") && m.contains("already linked")),
        "{taken:?}"
    );
    let after = f.items.rows.lock().map(|r| r.clone()).unwrap_or_default();
    assert_eq!(before, after, "nothing moved");
    assert_eq!(
        profile_of(&s, Key::Number(1)).await,
        json!({"bio": "ada bio"})
    );
    let again = s
        .items
        .update("users", Key::Number(1), &json!({"profile": 1}), &anyone())
        .await;
    assert!(again.is_ok(), "the item that holds it may name it again");
}

#[tokio::test]
async fn a_new_target_replaces_the_old_one_in_one_batch_and_the_old_one_is_kept_unlinked() {
    let (s, f) = world(vec![]).await;
    s.items
        .update("users", Key::Number(1), &json!({"profile": 2}), &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(
        profile_of(&s, Key::Number(1)).await,
        json!({"bio": "spare one"})
    );
    assert_eq!(
        user_of(&s, Key::Number(1)).await,
        json!(null),
        "the old profile still exists and points at nobody"
    );
    assert_eq!(f.items.batches.lock().map(|n| *n).unwrap_or_default(), 1);
}

#[tokio::test]
async fn an_item_is_made_or_changed_through_either_side_in_one_transaction() {
    let (s, f) = world(vec![]).await;
    let ada = json!({"profile": {"id": 1, "bio": "changed"}});
    s.items
        .update("users", Key::Number(1), &ada, &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(
        profile_of(&s, Key::Number(1)).await,
        json!({"bio": "changed"})
    );
    let cy = s
        .items
        .create(
            "users",
            &json!({"name": "Cy", "profile": {"bio": "cy bio"}}),
            &anyone(),
        )
        .await;
    assert_eq!(cy.ok(), Some(Key::Number(3)));
    assert_eq!(
        profile_of(&s, Key::Number(3)).await,
        json!({"bio": "cy bio"})
    );
    // From the side with the key: the user is made first, then the profile that points at it.
    let body = json!({"bio": "dee bio", "user": {"name": "Dee"}});
    let made = s.items.create("profiles", &body, &anyone()).await.unwrap();
    assert_eq!(user_of(&s, made).await, json!({"name": "Dee"}));
    let rows = f.items.rows.lock().map(|r| r.len()).unwrap_or_default();
    assert_eq!(
        rows, 9,
        "five to begin with, then a user and a profile made together, twice"
    );
    let swap = json!({"user": {"id": 2, "name": "Bo renamed"}});
    s.items
        .update("profiles", Key::Number(2), &swap, &anyone())
        .await
        .unwrap_or_default();
    assert_eq!(
        user_of(&s, Key::Number(2)).await,
        json!({"name": "Bo renamed"})
    );
}

#[tokio::test]
async fn a_refusal_in_the_middle_changes_nothing() {
    let (s, f) = world(vec![]).await;
    let before = f.items.rows.lock().map(|r| r.clone()).unwrap_or_default();
    let body = json!({"name": "Eve", "profile": {"nope": 1}});
    assert!(s.items.create("users", &body, &anyone()).await.is_err());
    let user_first = json!({"bio": "x", "user": {"name": "Eve", "nope": 1}});
    assert!(s
        .items
        .create("profiles", &user_first, &anyone())
        .await
        .is_err());
    for bad in [json!(true), json!([1]), json!({"id": {"x": 1}})] {
        assert!(s
            .items
            .update("users", Key::Number(1), &json!({"profile": bad}), &anyone())
            .await
            .is_err());
    }
    // A key of another kind than the related collection's is refused at the field, from the side with the key too (issue #996).
    for (coll, field) in [("users", "profile"), ("profiles", "user")] {
        let body = json!({ field: {"id": "abc"} });
        let refused = s.items.update(coll, Key::Number(1), &body, &anyone()).await;
        let why =
            format!("Value for field \"{field}\" in collection \"{coll}\" must be a whole number.");
        assert_eq!(refused, Err(ApiError::field(field, why)));
    }
    let after = f.items.rows.lock().map(|r| r.clone()).unwrap_or_default();
    assert_eq!(before, after);
}

#[tokio::test]
async fn the_caller_needs_the_grants_of_every_write_and_may_only_link_what_they_can_read() {
    let mut grants = vec![];
    for (coll, privilege) in [
        ("users", "select"),
        ("users", "update"),
        ("profiles", "select"),
    ] {
        grants.push(grant(ANON_ROLE, coll, privilege, "allow"));
    }
    let (s, _) = world(grants).await;
    let anon = Caller::anon();
    let may = s
        .items
        .update("users", Key::Number(2), &json!({"profile": 2}), &anon)
        .await;
    assert!(
        matches!(may, Err(ApiError::Forbidden)),
        "linking sets a field of a profile: needs update on profiles: {may:?}"
    );
    let make = s
        .items
        .update(
            "users",
            Key::Number(2),
            &json!({"profile": {"bio": "x"}}),
            &anon,
        )
        .await;
    assert!(matches!(make, Err(ApiError::Forbidden)), "{make:?}");
    let read = s
        .items
        .get("users", Key::Number(1), &fields("profile.bio"), &anon)
        .await
        .unwrap_or_default();
    assert_eq!(read, json!({"profile": {"bio": "ada bio"}}));
}
