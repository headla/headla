//! A one-to-one against real PostgreSQL (issue #125): users with at most one profile. The database enforces it with a
//! `UNIQUE` constraint on the key, so a second link is refused with a conflict that names the field (never database text), from
//! either side; deep reads and nested writes work from both sides. The rules, the conversion and the permissions are in
//! `one_to_one_rules.rs`.

mod one_to_one_common;

use headla_core::{ApiError, Caller, Query};
use headla_testkit::with_env;
use one_to_one_common::{people, read};
use serde_json::json;

#[tokio::test]
async fn created_and_read_from_both_sides_and_a_second_link_is_refused_with_a_409_naming_the_field()
{
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        people(&env, &sys, None, false).await;
        let items = &env.services.items;
        let ada = items.create("members", &json!({"name": "Ada"}), &sys).await.unwrap();
        let bo = items.create("members", &json!({"name": "Bo"}), &sys).await.unwrap();
        let first = items.create("profiles", &json!({"bio": "ada", "member": ada}), &sys).await.unwrap();
        assert_eq!(read(&env, "members", ada, "profile.bio", &sys).await, json!({"profile": {"bio": "ada"}}));
        assert_eq!(read(&env, "profiles", first, "member.name", &sys).await, json!({"member": {"name": "Ada"}}));
        assert_eq!(read(&env, "members", bo, "profile.bio", &sys).await, json!({"profile": null}));
        // From the side with the key: the database refuses, and says which field.
        let twice = items.create("profiles", &json!({"bio": "again", "member": ada}), &sys).await;
        match twice {
            Err(e @ ApiError::Duplicate(_)) => {
                assert_eq!(e.status(), 409);
                let text = e.to_string();
                assert!(text.contains("\"member\""), "{text}");
                assert!(!text.to_lowercase().contains("constraint") && !text.contains("violates"), "{text}");
            }
            other => panic!("{other:?}"),
        }
        // From the side without the key: the target is held by another item.
        let spare = items.create("profiles", &json!({"bio": "spare"}), &sys).await.unwrap();
        let taken = items.update("members", bo, &json!({"profile": first}), &sys).await;
        assert!(matches!(&taken, Err(e @ ApiError::Conflict(m)) if e.status() == 409 && m.contains("\"profile\"")), "{taken:?}");
        items.update("members", bo, &json!({"profile": spare}), &sys).await.unwrap();
        assert_eq!(read(&env, "profiles", spare, "member.name", &sys).await, json!({"member": {"name": "Bo"}}));
        // Two writers can not both take it: the constraint holds even when the check above is skipped.
        let direct = items.update("profiles", spare, &json!({"member": ada}), &sys).await;
        assert!(matches!(direct, Err(ApiError::Duplicate(_))), "{direct:?}");
    })
    .await;
}

#[tokio::test]
async fn nested_writes_make_and_change_the_linked_item_from_either_side_in_one_transaction() {
    with_env(true, |env| async move {
        let sys = Caller::system(None);
        people(&env, &sys, None, false).await;
        let items = &env.services.items;
        let cy = items
            .create(
                "members",
                &json!({"name": "Cy", "profile": {"bio": "cy"}}),
                &sys,
            )
            .await
            .unwrap();
        assert_eq!(
            read(&env, "members", cy, "profile.bio", &sys).await,
            json!({"profile": {"bio": "cy"}})
        );
        let dee = json!({"bio": "dee", "member": {"name": "Dee"}});
        let profile = items.create("profiles", &dee, &sys).await.unwrap();
        assert_eq!(
            read(&env, "profiles", profile, "member.name", &sys).await,
            json!({"member": {"name": "Dee"}})
        );
        let change = json!({"profile": {"id": 1, "bio": "cy edited"}});
        items.update("members", cy, &change, &sys).await.unwrap();
        assert_eq!(
            read(&env, "members", cy, "profile.bio", &sys).await,
            json!({"profile": {"bio": "cy edited"}})
        );
        let swap = json!({"member": {"id": cy, "name": "Cy renamed"}});
        let other = items
            .create("profiles", &json!({"bio": "loose"}), &sys)
            .await
            .unwrap();
        let refused = items.update("profiles", other, &swap, &sys).await;
        assert!(
            matches!(refused, Err(ApiError::Duplicate(_))),
            "cy already has a profile: {refused:?}"
        );
        // One transaction: nothing of the refused save was made, the rename included.
        assert_eq!(
            read(&env, "members", cy, "name", &sys).await,
            json!({"name": "Cy"})
        );
        // A refusal in the middle of a save undoes the user that was made first.
        let (before, _) = items
            .list("members", &Query::default(), &sys)
            .await
            .unwrap();
        let bad = json!({"bio": "x", "member": {"name": "Eve"}, "nope": 1});
        assert!(items.create("profiles", &bad, &sys).await.is_err());
        let (after, _) = items
            .list("members", &Query::default(), &sys)
            .await
            .unwrap();
        assert_eq!(before, after);
    })
    .await;
}
