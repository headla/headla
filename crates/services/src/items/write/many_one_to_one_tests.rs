//! The one-to-one links that the items of one list let go and take (issue #1446). A file beside `many_links_tests.rs`, which would be over
//! 300 lines with it.

use super::many_tests::{change, N};
use crate::items::one_to_one_world;
use headla_core::*;
use serde_json::json;

#[tokio::test]
async fn a_one_to_one_target_is_free_once_an_earlier_item_of_the_list_lets_it_go() {
    let (s, _) = one_to_one_world::world(vec![]).await;
    let list = json!([{"id": 1, "profile": null}, {"id": 2, "profile": 1}]);
    assert_eq!(change(&s, "users", list).await, Ok(vec![N(1), N(2)]));
    let (q, sys) = (profile_holder(), Caller::system(None));
    let held = s.items.get("profiles", N(1), &q, &sys).await;
    assert_eq!(held, Ok(json!({"user": 2})));
    // Profile 2 is free until the first item takes it: the second is refused as it would be after the first was saved.
    let list = json!([{"id": 1, "profile": 2}, {"id": 2, "profile": 2}]);
    let taken = change(&s, "users", list).await;
    assert!(
        matches!(&taken, Err(ApiError::Conflict(m)) if m.contains("already linked")),
        "{taken:?}"
    );
    // Profile 1 goes to a person the first item makes, so what the second says of its holder before that leaves it alone.
    let (s, _) = one_to_one_world::world(vec![]).await;
    let ada = json!({"id": 1, "name": "Ada", "profile": null});
    let list = json!([{"id": 1, "user": {"name": "Dee"}}, {"id": 2, "user": ada}]);
    assert_eq!(change(&s, "profiles", list).await, Ok(vec![N(1), N(2)]));
    for (profile, user) in [(1, 3), (2, 1)] {
        let held = s.items.get("profiles", N(profile), &q, &sys).await;
        assert_eq!(held, Ok(json!({ "user": user })), "profile {profile}");
    }
}

fn profile_holder() -> Query {
    Query {
        fields: vec!["user".into()],
        ..Query::default()
    }
}

#[tokio::test]
async fn a_one_to_one_target_that_the_list_makes_is_let_go_or_taken_by_the_next_item() {
    let (s, f) = one_to_one_world::world(vec![]).await;
    let (q, sys) = (profile_holder(), Caller::system(None));
    let list = json!([{"id": 2, "profile": {"bio": "new"}}, {"id": 2, "profile": null}]);
    assert_eq!(change(&s, "users", list).await, Ok(vec![N(2), N(2)]));
    let held = s.items.get("profiles", N(4), &q, &sys).await;
    assert_eq!(held, Ok(json!({ "user": null })));
    // A profile that one item makes with a key is free for the next one, and held after that.
    let mut writer = Field::new("writer", headla_core::model::types::m2o::TYPE);
    writer.related_collection = Some("users".into());
    let mut drafts = Field::new("drafts", headla_core::model::types::o2m::TYPE);
    drafts.related_collection = Some("profiles".into());
    drafts.related_field = Some("writer".into());
    if let Ok(mut live) = f.snap.snap.lock() {
        live.collections[0].fields.push(drafts);
        live.collections[1].fields.push(writer);
    }
    let make = json!({"id": 1, "drafts": {"create": [{"id": 9, "bio": "new"}]}});
    let take = |user: i64| json!({"id": user, "profile": 9});
    let twice = change(&s, "users", json!([make, take(2), take(1)])).await;
    assert!(matches!(&twice, Err(ApiError::Conflict(_))), "{twice:?}");
    let once = change(&s, "users", json!([make, take(2)])).await;
    assert_eq!(once, Ok(vec![N(1), N(2)]));
    let held = s.items.get("profiles", N(9), &q, &sys).await;
    assert_eq!(held, Ok(json!({ "user": 2 })));
}
