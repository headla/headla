//! Settings, activity and user management against PostgreSQL.

use headla_core::{
    ActivityQuery, ApiError, Caller, Key, Settings, SettingsPatch, FIELDS, PUBLIC_FIELDS,
};
use headla_services::{NewUser, OwnSession, UserPatch};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::json;

/// Every entry, newest first.
fn all() -> ActivityQuery {
    ActivityQuery {
        limit: -1,
        ..Default::default()
    }
}

fn patch(v: serde_json::Value) -> SettingsPatch {
    SettingsPatch::from_json(&v).unwrap()
}

#[tokio::test]
async fn settings_save_and_load_through_one_row() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let settings = &env.services.settings;
        let change = patch(json!({
            "project_name": "Tested", "default_language": "de", "signin_image_url": "/media/a.jpg",
            "signin_image_side": "left", "password_min_length": 20, "default_time_zone": "Asia/Rangoon",
        }));
        let (saved, _) = settings.update(&change, &admin).await.unwrap();
        let (again, visible) = settings.get(&admin).await.unwrap();
        assert_eq!(saved, again);
        assert_eq!(visible.len(), FIELDS.len());
        assert_eq!(
            (again.project_name.as_str(), again.default_language.as_str()),
            ("Tested", "de")
        );
        assert_eq!(again.default_time_zone.as_deref(), Some("Asia/Yangon"), "by its one name (#109)");
        assert_eq!(
            (
                again.signin_image_side.as_str(),
                again.signin_image_url.as_deref(),
                again.password_min_length
            ),
            ("left", Some("/media/a.jpg"), 20)
        );
        assert!(settings.health().await.postgres);
        let log = env.services.activity.list(&all(), &admin).await.unwrap();
        let entry = &log[0];
        assert_eq!(
            (
                entry.action.as_str(),
                entry.collection.as_str(),
                entry.item.as_str()
            ),
            ("update", "settings", "project")
        );
        assert_eq!(
            entry.before.as_ref().map(|b| b["project_name"].clone()),
            Some(json!("Headla Demo"))
        );
        assert_eq!(
            entry.after.as_ref().map(|a| a["project_name"].clone()),
            Some(json!("Tested"))
        );
    })
    .await;
}

#[tokio::test]
async fn public_settings_are_open_and_private_ones_are_not() {
    with_env(true, |env| async move {
        let settings = &env.services.settings;
        let (_, anon) = settings.get(&Caller::anon()).await.unwrap();
        assert_eq!(
            anon,
            PUBLIC_FIELDS.to_vec(),
            "signed out: the public fields only"
        );
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let (_, seen) = settings.get(&editor).await.unwrap();
        assert!(
            !seen.contains(&"password_min_length"),
            "an editor has no grant on the settings"
        );
        let change = patch(json!({"project_name": "Hijacked"}));
        assert!(matches!(
            settings.update(&change, &editor).await,
            Err(ApiError::Forbidden)
        ));
        assert!(matches!(
            settings.update(&change, &Caller::anon()).await,
            Err(ApiError::Forbidden)
        ));
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (_, seen) = settings.get(&admin).await.unwrap();
        assert!(seen.contains(&"password_min_length"));
        assert_eq!(settings.project_name().await.unwrap(), "Headla Demo");
    })
    .await;
}

#[tokio::test]
async fn invalid_settings_are_refused_field_by_field_and_not_stored() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let settings = &env.services.settings;
        let bad = patch(json!({"default_language": "xx_YY", "default_time_zone": "Mars/Base", "signin_image_url": "javascript:x", "password_min_length": 2}));
        let fields: Vec<String> = settings
            .update(&bad, &admin)
            .await
            .unwrap_err()
            .field_errors()
            .into_iter()
            .map(|f| f.field)
            .collect();
        assert_eq!(fields, ["default_language", "default_time_zone", "signin_image_url", "password_min_length"]);
        let (now, _) = settings.get(&admin).await.unwrap();
        assert_eq!(now, Settings { project_name: "Headla Demo".into(), two_factor_offer_closed: true, ..Settings::default() });
    })
    .await;
}

/// A new user with the password "long enough pass".
fn new_user(email: &str, first_name: &str, roles: &[&str]) -> NewUser {
    NewUser {
        email: email.into(),
        password: "long enough pass".into(),
        first_name: first_name.into(),
        last_name: String::new(),
        roles: roles.iter().map(|r| r.to_string()).collect(),
    }
}

#[tokio::test]
async fn users_are_created_changed_and_removed() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let users = &env.services.users;
        let id = users
            .create(new_user("New@Example.com", "Nia", &["author"]), &admin)
            .await
            .unwrap();
        let again = new_user("new@example.com", "", &[]);
        assert!(matches!(
            users.create(again, &admin).await,
            Err(ApiError::Duplicate(_))
        ));
        let me = env
            .caller("new@example.com", "long enough pass")
            .await
            .unwrap();
        let mine = UserPatch {
            last_name: Some("Renamed".into()),
            ..Default::default()
        };
        let own = users.update(&id, &mine, &me).await.unwrap();
        assert_eq!(own, OwnSession::Kept, "a new name keeps the session");
        // A password is changed with the current one, not through the profile patch.
        let own = UserPatch {
            password: Some("another one pass".into()),
            ..Default::default()
        };
        assert!(users.update(&id, &own, &me).await.is_err());
        let auth = &env.services.auth;
        auth.change_password(&me, "long enough pass", "another one pass")
            .await
            .unwrap();
        assert!(env
            .caller("new@example.com", "another one pass")
            .await
            .is_ok());
        let profile = users.me(&me).await.unwrap();
        assert_eq!(
            (profile.user.user.last_name.as_str(), profile.superuser),
            ("Renamed", false)
        );
        assert!(users.get(&id, &me).await.is_ok());
        users.delete(&id, &admin).await.unwrap();
        assert!(users.find(&id).await.is_err());
    })
    .await;
}

#[tokio::test]
async fn activity_is_sorted_filtered_and_paged() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let activity = &env.services.activity;
        let sort = |s: &str| ActivityQuery {
            limit: -1,
            sort: vec![s.into()],
            ..Default::default()
        };
        let by_action = activity.list(&sort("action"), &admin).await.unwrap();
        let actions: Vec<&str> = by_action.iter().map(|a| a.action.as_str()).collect();
        let mut sorted = actions.clone();
        sorted.sort();
        assert_eq!(actions, sorted, "ascending by action");
        let newest = activity.list(&sort("-id"), &admin).await.unwrap();
        let oldest = activity.list(&sort("id"), &admin).await.unwrap();
        assert_eq!(newest.first().map(|a| a.id), oldest.last().map(|a| a.id));
        let bad = activity.list(&sort("password"), &admin).await;
        assert!(matches!(bad, Err(ApiError::InvalidQuery(_))));
        let second_page = ActivityQuery {
            limit: 1,
            offset: 1,
            ..Default::default()
        };
        let page = activity.list(&second_page, &admin).await.unwrap();
        assert_eq!(page.first().map(|a| a.id), newest.get(1).map(|a| a.id));
        let item = &env.services.items;
        item.update(
            "articles",
            Key::Number(1),
            &serde_json::json!({"views": 3}),
            &admin,
        )
        .await
        .unwrap();
        let history = activity.history("articles", "1", 10, &admin).await.unwrap();
        assert!(!history.is_empty());
        assert!(history
            .iter()
            .all(|a| a.collection == "articles" && a.item == "1"));
        assert_eq!(history[0].action, "update");
    })
    .await;
}

/// The demo's roles in the order of `GET /roles` with no sort (issue #736: the stored order).
const PLAIN_ROLE_ORDER: &str = "Administrator, Anonymous, Author, Editor, Signed in";

#[tokio::test]
async fn users_and_roles_are_sorted() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let sort = |s: &str| vec![s.to_string()];
        let emails = |list: Vec<headla_services::UserWithRoles>| -> Vec<String> {
            list.into_iter().map(|u| u.user.email).collect()
        };
        let asc = emails(
            env.services
                .users
                .list(&sort("email"), &admin)
                .await
                .unwrap(),
        );
        let desc = emails(
            env.services
                .users
                .list(&sort("-email"), &admin)
                .await
                .unwrap(),
        );
        assert_eq!(asc.first(), Some(&"admin@example.com".to_string()));
        assert_eq!(asc.iter().rev().cloned().collect::<Vec<_>>(), desc);
        let bad = env
            .services
            .users
            .list(&sort("password_hash"), &admin)
            .await;
        assert!(matches!(bad, Err(ApiError::InvalidQuery(_))));
        let roles = env
            .services
            .roles
            .list(&sort("-members"), &admin)
            .await
            .unwrap();
        let counts: Vec<usize> = roles.iter().map(|r| r.members.len()).collect();
        assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{counts:?}");
        let names = env
            .services
            .roles
            .list(&sort("name"), &admin)
            .await
            .unwrap();
        assert_eq!(
            names.first().map(|r| r.role.name.as_str()),
            Some("Administrator")
        );
        // The Kind column (issue #546): the built-in roles first, then the custom ones; the other way round with "-kind".
        for (key, first) in [("kind", true), ("-kind", false)] {
            let list = env.services.roles.list(&sort(key), &admin).await.unwrap();
            let kinds: Vec<bool> = list.iter().map(|r| r.role.built_in()).collect();
            assert_eq!(kinds.first(), Some(&first), "{key}: {kinds:?}");
            assert!(
                kinds.windows(2).all(|w| w[0] == first || w[1] != first),
                "{key}: {kinds:?}"
            );
        }
        // With no sort asked for, the stored order (issue #736; role_list_order.rs tells it apart from the admin's kind,name).
        let plain = env.services.roles.list(&[], &admin).await.unwrap();
        let named: Vec<&str> = plain.iter().map(|r| r.role.name.as_str()).collect();
        assert_eq!(named.join(", "), PLAIN_ROLE_ORDER);
    })
    .await;
}
