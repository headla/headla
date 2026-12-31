//! Activity entries keep what an item change did: the changed fields before and
//! after, and the request that made it. Against PostgreSQL.

use headla_core::ActivityQuery;
use headla_core::Key;
use headla_testkit::with_env;
use headla_testkit::ADMIN_PW;
use serde_json::json;

fn history(item: &str) -> ActivityQuery {
    ActivityQuery {
        limit: -1,
        item: Some(("articles".into(), item.into())),
        ..Default::default()
    }
}

#[tokio::test]
async fn an_update_keeps_only_the_changed_fields_with_the_request_reference() {
    with_env(true, |env| async move {
        let mut admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        admin.request = Some("req-77".into());
        let items = &env.services.items;
        items
            .update(
                "articles",
                Key::Number(1),
                &json!({"title": "Renamed", "views": 1840}),
                &admin,
            )
            .await
            .unwrap();
        let log = env
            .services
            .activity
            .list(&history("1"), &admin)
            .await
            .unwrap();
        let entry = log.first().unwrap();
        assert_eq!(entry.action, "update");
        assert_eq!(entry.request_id.as_deref(), Some("req-77"));
        let (before, after) = (entry.before.clone().unwrap(), entry.after.clone().unwrap());
        assert_eq!(
            before["title"],
            json!("Getting started with headless content")
        );
        assert_eq!(after["title"], json!("Renamed"));
        assert!(
            before.get("views").is_none(),
            "views did not change: {before}"
        );
        assert!(before.get("slug").is_none() && after.get("slug").is_none());
    })
    .await;
}

#[tokio::test]
async fn create_keeps_the_new_row_and_delete_the_old_one() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let items = &env.services.items;
        let id = items
            .create(
                "articles",
                &json!({"title": "Short lived", "slug": "short-lived"}),
                &admin,
            )
            .await
            .unwrap();
        items.delete("articles", id, &admin).await.unwrap();
        let log = env
            .services
            .activity
            .list(&history(&id.to_string()), &admin)
            .await
            .unwrap();
        let (deleted, created) = (&log[0], &log[1]);
        assert_eq!(
            (deleted.action.as_str(), created.action.as_str()),
            ("delete", "create")
        );
        assert!(created.before.is_none());
        assert_eq!(
            created.after.as_ref().map(|a| a["title"].clone()),
            Some(json!("Short lived"))
        );
        assert!(deleted.after.is_none());
        assert_eq!(
            deleted.before.as_ref().map(|b| b["slug"].clone()),
            Some(json!("short-lived"))
        );
    })
    .await;
}

#[tokio::test]
async fn entries_filter_by_action_user_collection_and_day() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        env.services
            .items
            .update("articles", Key::Number(2), &json!({"title": "Two"}), &admin)
            .await
            .unwrap();
        let by = |f: &dyn Fn(&mut ActivityQuery)| {
            let mut q = ActivityQuery {
                limit: -1,
                ..Default::default()
            };
            f(&mut q);
            q
        };
        let list = |q: ActivityQuery| {
            let services = &env.services;
            let admin = admin.clone();
            async move { services.activity.list(&q, &admin).await.unwrap() }
        };
        let updates = list(by(&|q| q.action = Some("update".into()))).await;
        assert!(updates.iter().all(|a| a.action == "update") && !updates.is_empty());
        let mine = list(by(&|q| q.user = admin.user.clone())).await;
        assert!(mine.iter().all(|a| a.user == admin.user));
        let coll = list(by(&|q| q.collection = Some("articles".into()))).await;
        assert!(coll.iter().all(|a| a.collection == "articles") && !coll.is_empty());
        let future = list(by(&|q| q.from = Some("2999-01-01".into()))).await;
        assert!(future.is_empty());
        let past = list(by(&|q| q.to = Some("2000-01-01".into()))).await;
        assert!(past.is_empty());
        let today = list(by(&|q| q.from = Some("2000-01-01".into()))).await;
        assert!(!today.is_empty());
        role_changes(&env, &admin).await;
        demo_roles_were_made(&env, &admin).await;
    })
    .await;
}

/// The entries `who` gets for one role (by id), newest first.
async fn role_log(
    env: &headla_testkit::Env,
    who: &headla_core::Caller,
    role: &str,
) -> Vec<headla_core::Activity> {
    let q = ActivityQuery {
        limit: -1,
        role: Some(role.to_string()),
        ..Default::default()
    };
    env.services.activity.list(&q, who).await.unwrap()
}

/// Issue #423: the changes of one role are its own entries, its grants and its row policies, a deleted policy too. A grant
/// given by the role's key is logged under the role's id, as the admin asks by id.
async fn role_changes(env: &headla_testkit::Env, admin: &headla_core::Caller) {
    let roles = &env.services.roles;
    let author = roles.get("author", admin).await.unwrap().role.id;
    roles
        .set_grant("author", "articles", "delete", Some("deny"), None, admin)
        .await
        .unwrap();
    roles
        .set_grant("editor", "articles", "delete", Some("deny"), None, admin)
        .await
        .unwrap();
    let body = json!({"role": "author", "collection": "articles", "privilege": "select", "name": "mine", "using": {"views": {"_gt": 1}}});
    let policy = roles.save_row_policy(None, &body, admin).await.unwrap();
    let kinds = |l: &[headla_core::Activity]| {
        l.iter()
            .map(|a| (a.collection.clone(), a.action.clone()))
            .collect::<Vec<_>>()
    };
    let pair = |c: &str, a: &str| (c.to_string(), a.to_string());
    let before = kinds(&role_log(env, admin, &author).await);
    assert_eq!(
        before.get(..2),
        Some(&[pair("row_policies", "create"), pair("grants", "update")][..]),
        "{before:?}"
    );
    roles.delete_row_policy(policy, admin).await.unwrap();
    let of_author = role_log(env, admin, &author).await;
    let after = kinds(&of_author);
    assert_eq!(
        after.get(..2),
        Some(&[pair("row_policies", "delete"), pair("grants", "update")][..]),
        "{after:?}"
    );
    assert!(
        of_author
            .iter()
            .all(|a| a.collection != "grants" || a.item.starts_with(&format!("{author}:"))),
        "{after:?}"
    );
    member_changes(env, admin, &author).await;
    members_stay_hidden(env, admin, &author).await;
}

/// The id of the demo's editor.
async fn editor_id(env: &headla_testkit::Env, admin: &headla_core::Caller) -> String {
    let users = env.services.users.list(&[], admin).await.unwrap();
    let editor = users
        .into_iter()
        .find(|u| u.user.email == "editor@example.com");
    editor.unwrap().user.id
}

/// Change the roles or the first name of user `id`.
async fn change_user(
    env: &headla_testkit::Env,
    admin: &headla_core::Caller,
    id: &str,
    (roles, first_name): (Option<Vec<String>>, Option<String>),
) {
    let patch = headla_services::UserPatch {
        roles,
        first_name,
        ..Default::default()
    };
    let own = env.services.users.update(id, &patch, admin).await.unwrap();
    assert_eq!(own, headla_services::OwnSession::Kept, "someone else");
}

/// Issue #423: a person given or taken out of a role is a change of that role (the entry is logged under `users`); a change
/// of the same person that leaves the role alone is not.
async fn member_changes(env: &headla_testkit::Env, admin: &headla_core::Caller, role: &str) {
    let editor = editor_id(env, admin).await;
    change_user(
        env,
        admin,
        &editor,
        (Some(vec!["editor".into(), role.into()]), None),
    )
    .await;
    let added = role_log(env, admin, role).await;
    let first = added
        .first()
        .map(|a| (a.collection.as_str(), a.item.as_str()));
    assert_eq!(first, Some(("users", editor.as_str())), "{added:?}");
    change_user(env, admin, &editor, (None, Some("Eddie".into()))).await;
    let renamed = role_log(env, admin, role).await.len();
    assert_eq!(
        renamed,
        added.len(),
        "a change of the name is not a change of the role"
    );
    change_user(env, admin, &editor, (Some(vec!["editor".into()]), None)).await;
    let removed = role_log(env, admin, role).await;
    let newest = removed.first().map(|a| a.collection.as_str());
    assert_eq!(
        (removed.len(), newest),
        (added.len() + 1, Some("users")),
        "{removed:?}"
    );
}

/// Review of issue #423: the role filter finds member changes and row policies by the values of the entries, which the log
/// hides from a caller who may not read people or row policies. Such a caller (here an editor given only the log) gets the
/// role's own entries and grants, never the entries that would say who was given the role or taken out of it.
async fn members_stay_hidden(env: &headla_testkit::Env, admin: &headla_core::Caller, role: &str) {
    let roles = &env.services.roles;
    roles
        .set_grant(
            "editor",
            "headla:activity",
            "select",
            Some("allow"),
            None,
            admin,
        )
        .await
        .unwrap();
    let reader = env
        .caller("editor@example.com", headla_testkit::EDITOR_PW)
        .await
        .unwrap();
    let seen = role_log(env, &reader, role).await;
    assert!(
        !seen.is_empty(),
        "the role's own entries and grants are listed"
    );
    assert!(
        seen.iter()
            .all(|a| a.collection == "roles" || a.collection == "grants"),
        "{seen:?}"
    );
    let all = role_log(env, admin, role).await;
    assert!(all.iter().any(|a| a.collection == "users"), "{all:?}");
}

/// Issue #423: a fresh demo keeps the entry that made each demo role (the seeding clears the rest of its log), so the page of a
/// role names a real date for when it was made and last changed.
async fn demo_roles_were_made(env: &headla_testkit::Env, admin: &headla_core::Caller) {
    let editor = env.services.roles.get("editor", admin).await.unwrap();
    let editor = editor.role.id;
    let log = role_log(env, admin, &editor).await;
    let made = log
        .last()
        .map(|a| (a.collection.as_str(), a.action.as_str(), a.item.as_str()));
    assert_eq!(made, Some(("roles", "create", editor.as_str())), "{log:?}");
}
