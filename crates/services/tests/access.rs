//! Roles, grants and row policies against PostgreSQL: deny beats allow in the
//! API and in the database, column grants, and policy changes taking effect.

use headla_core::demo::ADMINISTRATOR_ROLE_ID;
use headla_core::{AccessPolicyPatch, ApiError, Caller, Key, Query};
use headla_services::{NewUser, RolePatch, UserPatch};
use headla_testkit::wait::{beside, overlapping};
use headla_testkit::{with_env, Env};
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::json;

/// A "No deletes" role with a deny grant, given to the editor. Returns (role id, editor id).
async fn editor_with_deny(env: &Env, admin: &Caller) -> (String, String) {
    let roles = &env.services.roles;
    let id = roles.create("No deletes", "check", admin).await.unwrap();
    roles
        .set_grant(&id, "articles", "delete", Some("deny"), None, admin)
        .await
        .unwrap();
    let users = env.services.users.list(&[], admin).await.unwrap();
    let editor = users
        .into_iter()
        .find(|u| u.user.email == "editor@example.com")
        .unwrap();
    let both = UserPatch {
        roles: Some(vec!["editor".into(), id.clone()]),
        ..Default::default()
    };
    let own = env.services.users.update(&editor.user.id, &both, admin);
    assert_eq!(
        own.await.unwrap(),
        headla_services::OwnSession::Kept,
        "the administrator changes someone else"
    );
    (id, editor.user.id)
}

#[tokio::test]
async fn deny_beats_allow_end_to_end() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (id, editor_id) = editor_with_deny(&env, &admin).await;
        let as_editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let items = &env.services.items;
        assert!(matches!(
            items.delete("articles", Key::Number(5), &as_editor).await,
            Err(ApiError::Forbidden)
        ));
        assert!(items
            .update("articles", Key::Number(5), &json!({"views": 1}), &as_editor)
            .await
            .is_ok());
        let roles = &env.services.roles;
        assert_eq!(
            roles.get(&id, &admin).await.unwrap().members,
            vec![editor_id]
        );
        let patch = RolePatch {
            description: Some("changed".into()),
            ..Default::default()
        };
        roles.update(&id, &patch, &admin).await.unwrap();
        let grants = roles.grants(&admin).await.unwrap();
        let grant = grants.into_iter().find(|g| g.role_id == id).unwrap();
        roles.delete_grant(grant.id, &admin).await.unwrap();
        let deleted = roles.delete(&id, &admin).await.unwrap();
        assert!(
            deleted.own.is_none(),
            "the administrator did not hold the role"
        );
        assert!(roles.find(&id).await.is_err());
    })
    .await;
}

// The closest test is `deny_beats_allow_end_to_end` above, which gives the editor the same second role; it cannot be extended, because it
// is already near 50 lines.
/// Issue #754: the editor's own role keeps it to drafts, and its second role, which has no grant to change articles, holds a rule about
/// the signed-in person. That rule is not in force, so the refusal names the rule that refused.
#[tokio::test]
async fn a_refusal_names_the_policy_that_refused() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (second, _) = editor_with_deny(&env, &admin).await;
        let roles = &env.services.roles;
        let drafts = json!({"role": "editor", "collection": "articles", "privilege": "update", "name": "drafts only",
            "using": {"status": {"_eq": "draft"}}});
        roles.save_row_policy(None, &drafts, &admin).await.unwrap();
        let own = json!({"role": second, "collection": "articles", "privilege": "update", "name": "own articles",
            "using": {"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}});
        roles.save_row_policy(None, &own, &admin).await.unwrap();
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        // Article 2 is published.
        let refused = env.services.items.update("articles", Key::Number(2), &json!({"title": "Taken"}), &editor).await;
        let named = "Not allowed by the row policies of your role: \"drafts only\".";
        assert!(matches!(&refused, Err(ApiError::ForbiddenBecause(m)) if m == named), "{refused:?}");
    })
    .await;
}

#[tokio::test]
async fn row_policies_and_column_grants_take_effect() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let roles = &env.services.roles;
        let anon = Caller::anon();
        let items = &env.services.items;
        let body = json!({"role": "anon", "collection": "articles", "privilege": "select", "name": "popular", "using": {"views": {"_gt": 1000}}});
        let id = roles.save_row_policy(None, &body, &admin).await.unwrap();
        let (data, _) = items.list("articles", &Query::default(), &anon).await.unwrap();
        assert_eq!(data.as_array().unwrap().len(), 3, "published OR popular");
        roles.save_row_policy(Some(id), &json!({"name": "very popular"}), &admin).await.unwrap();
        assert_eq!(roles.row_policy(id).await.unwrap().name, "very popular");
        roles.delete_row_policy(id, &admin).await.unwrap();
        let cols = Some(vec!["title".to_string()]);
        roles.set_grant("author", "articles", "update", Some("allow"), cols, &admin).await.unwrap();
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let views = items.update("articles", Key::Number(1), &json!({"views": 5}), &author).await;
        assert!(matches!(views, Err(ApiError::ForbiddenBecause(_))));
        assert!(items.update("articles", Key::Number(1), &json!({"title": "T"}), &author).await.is_ok());
        // The Administrator role can't be deleted and stays a superuser: no change of a role turns that off (issue #508).
        assert!(matches!(roles.delete("administrator", &admin).await, Err(ApiError::InvalidPayload(_))));
        assert!(roles.find("administrator").await.unwrap().role.is_superuser);
    })
    .await;
}

/// A second administrator, made by the first: their id.
async fn second_administrator(env: &Env, admin: &Caller) -> String {
    let new = NewUser {
        email: "second-admin@example.com".into(),
        password: "a second administrator 8841".into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec!["administrator".into()],
    };
    env.services.users.create(new, admin).await.unwrap()
}

/// Closest existing test: `the_last_administrator_stays_and_a_second_one_can_go` in `crates/server/tests/administrators.rs`. It sends one
/// request at a time through the router; two changes at once need the services side by side, and that file holds the HTTP answers.
#[tokio::test]
async fn two_administrators_removed_at_once_leave_one() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let first = admin.user.clone().unwrap();
        let second = second_administrator(&env, &admin).await;
        let sys = Caller::system(None);
        let users = &env.services.users;
        let suspend = UserPatch {
            status: Some("suspended".into()),
            ..Default::default()
        };
        // The two changes overlap from start to commit: each waits until the other one has read (issue #609).
        let (a, b) = overlapping(
            &env.db.pool,
            &[&first, &second],
            users.update(&first, &suspend, &sys),
            users.delete(&second, &sys),
        )
        .await;
        // The update answers with the caller's session, the delete with nothing: compare their errors.
        let refused = [a.as_ref().err(), b.as_ref().err()]
            .into_iter()
            .flatten()
            .filter(|e| e.code() == "STATE_CONFLICT")
            .count();
        assert_eq!((refused, a.is_ok() || b.is_ok()), (1, true), "{a:?} {b:?}");
        let left = users.list(&[], &sys).await.unwrap();
        let active_admins = left
            .iter()
            .filter(|u| {
                u.user.status == "active" && u.roles.iter().any(|r| r == ADMINISTRATOR_ROLE_ID)
            })
            .count();
        assert_eq!(active_admins, 1);
    })
    .await;
}

/// A person who may change people but holds no other right: the caller, and the id of the one role they hold.
async fn user_manager(env: &Env, admin: &Caller) -> (Caller, String) {
    let roles = &env.services.roles;
    let role = roles.create("People", "", admin).await.unwrap();
    let (users, allow) = ("headla:users", Some("allow"));
    let grant = roles.set_grant(&role, users, "update", allow, None, admin);
    grant.await.unwrap();
    let (email, password) = ("people@example.com", "a manager of people 5521");
    let new = NewUser {
        email: email.into(),
        password: password.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![role.clone()],
    };
    env.services.users.create(new, admin).await.unwrap();
    (env.caller(email, password).await.unwrap(), role)
}

fn roles_only(roles: &[&str]) -> UserPatch {
    UserPatch {
        roles: Some(roles.iter().map(|r| r.to_string()).collect()),
        ..Default::default()
    }
}

/// Issue #1106: a user manager names the Editor role a person has now (allowed: nothing changes for it) while an administrator takes that
/// role away. It is an ordinary role: a user manager may not touch the account of an administrator at all (issue #1093). Closest existing test: `two_administrators_removed_at_once_leave_one` above, which overlaps two changes of two
/// people and counts administrators; this one overlaps two changes of one person's roles, with a caller who may not give the role.
#[tokio::test]
async fn two_role_changes_at_once_do_not_bring_a_role_back() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let person = editor.user.unwrap();
        let editors = env.services.roles.find("editor").await.unwrap().role.id;
        let (manager, own) = user_manager(&env, &admin).await;
        let users = &env.services.users;
        let (with_own, as_it_is) = (roles_only(&[&editors, &own]), roles_only(&[&editors]));
        let none = roles_only(&[]);
        for (named, writes) in [(&with_own, true), (&as_it_is, false)] {
            let reset = users.update(&person, &as_it_is, &admin).await.unwrap();
            assert_eq!(reset, headla_services::OwnSession::Kept);
            let (taken, kept) = overlapping(
                &env.db.pool,
                &[&person],
                users.update(&person, &none, &admin),
                users.update(&person, named, &manager),
            )
            .await;
            let held = users.find(&person).await.unwrap().roles;
            let codes = [&taken, &kept].map(|r| r.as_ref().err().map(|e| (e.status(), e.code())));
            let refused = Some((409, "STATE_CONFLICT"));
            // Two lists that both change something: the one saved last was checked against roles the person no longer has.
            // A list that changes nothing writes nothing, so the role that is taken away stays away.
            let mut both = vec![editors.clone(), own.clone()];
            both.sort();
            match codes {
                [None, None] => assert_eq!((writes, held), (false, vec![])),
                [None, second] => assert_eq!((writes, second, held), (true, refused, vec![])),
                [first, None] => assert_eq!((writes, first, held), (true, refused, both)),
                both_refused => panic!("one change is saved: {both_refused:?}"),
            }
        }
    })
    .await;
}

/// Issue #1180: a change of a name saved beside a change of the description, which was read before that change counts, keeps it.
/// Closest existing test: `two_role_changes_at_once_do_not_bring_a_role_back` above, which overlaps two changes of a person and is near
/// 50 lines; this one is about the role and the access policy themselves.
#[tokio::test]
async fn a_rename_keeps_a_description_that_is_saved_meanwhile() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (roles, pool) = (&env.services.roles, &env.db.pool);
        let patch = RolePatch {
            name: Some("Staff".into()),
            ..Default::default()
        };
        let other = "UPDATE headla_roles SET description = 'Theirs' WHERE name = 'Editor'";
        let renamed = beside(pool, other, roles.update("editor", &patch, &admin)).await;
        assert_eq!(renamed, Ok(()));
        let role = roles.find("editor").await.unwrap().role;
        assert_eq!(
            (role.name.as_str(), role.description.as_str()),
            ("Staff", "Theirs")
        );
        let made = roles
            .create_access_policy("Reviewing", "Ours", &admin)
            .await;
        let id = made.unwrap().policy.id;
        let patch = AccessPolicyPatch {
            name: Some("Proofreading".into()),
            description: None,
        };
        let other = "UPDATE headla_roles SET description = 'Theirs' WHERE name = 'Reviewing'";
        let change = roles.update_access_policy(&id, &patch, &admin);
        let answer = beside(pool, other, change).await.unwrap();
        assert_eq!(
            (
                answer.policy.name.as_str(),
                answer.policy.description.as_str()
            ),
            ("Proofreading", "Theirs")
        );
        assert_eq!(roles.access_policy(&id, &admin).await, Ok(answer));
    })
    .await;
}
