//! UserService with fake repositories: new users, the last superuser, changing yourself.

use super::*;
use crate::testing::{actions, next_event, role, services, user};

fn snap() -> Snapshot {
    Snapshot {
        roles: vec![
            role(ANON_ROLE, false),
            role("admin", true),
            role("editor", false),
        ],
        user_roles: vec![UserRole {
            user_id: "a".into(),
            role_id: "admin".into(),
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn new_users_are_checked() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let new = |email: &str, password: &str, roles: &[&str]| NewUser {
        email: email.into(),
        password: password.into(),
        first_name: " Ann ".into(),
        last_name: " Berg ".into(),
        roles: roles.iter().map(|r| r.to_string()).collect(),
    };
    assert!(s
        .users
        .create(new("bad", "long enough pass", &[]), &sys)
        .await
        .is_err());
    assert!(s
        .users
        .create(new("x@y.z", "short", &[]), &sys)
        .await
        .is_err());
    assert!(s
        .users
        .create(new("x@y.z", "long enough pass", &["anon"]), &sys)
        .await
        .is_err());
    assert!(s
        .users
        .create(new("x@y.z", "long enough pass", &["ghost"]), &sys)
        .await
        .is_err());
    let id = s
        .users
        .create(new("X@Y.Z", "long enough pass", &["editor"]), &sys)
        .await
        .unwrap_or_default();
    let made = s.users.find(&id).await.ok();
    assert_eq!(made.as_ref().map(|u| u.user.email.as_str()), Some("x@y.z"));
    let names = made.map(|u| (u.user.first_name, u.user.last_name));
    assert_eq!(names, Some(("Ann".to_string(), "Berg".to_string())));
    assert_eq!(actions(&f.log), vec![format!("create users {id}")]);
    assert!(s
        .users
        .create(new("x@y.z", "long enough pass", &[]), &Caller::anon())
        .await
        .is_err());
}

/// The longest name of a person (issue #1883), on each way that stores one. New: the closest, `new_users_are_checked` above, makes people
/// only; this also needs one who exists and an invite.
#[tokio::test]
async fn a_name_has_at_most_100_characters_wherever_it_is_stored() {
    // Characters are counted, not bytes, and not the spaces around the name.
    let (longest, longer) = ("é".repeat(100), "é".repeat(101));
    let padded = format!(" {longest} ");
    for field in ["first_name", "last_name"] {
        for way in ["own", "other", "new", "invite"] {
            let (s, f) = services(snap());
            f.users.add(user("e", "e@example.com"), &["editor"]);
            let refused = store_name(&s, way, (field, &longer)).await;
            let errors = refused.as_ref().map_err(|e| {
                let fields = e.field_errors().into_iter().map(|f| f.field);
                (e.status(), e.code(), fields.collect::<Vec<_>>())
            });
            let want = (400, "VALIDATION_FAILED", vec![field.to_string()]);
            assert_eq!(errors, Err(want), "{way}");
            assert_eq!(actions(&f.log), Vec::<String>::new(), "{way} {field}");

            let id = store_name(&s, way, (field, &padded)).await.unwrap();
            let stored = s.users.find(&id).await.unwrap().user;
            let names = (stored.first_name.as_str(), stored.last_name.as_str());
            let want = match field {
                "first_name" => (longest.as_str(), ""),
                _ => ("", longest.as_str()),
            };
            assert_eq!(names, want, "{way}");
        }
    }
}

/// Store the name `text` in `field` by one way: a change of the `own` account or of an`other` one, a `new` person or an `invite`; the id.
async fn store_name(
    s: &crate::Services,
    way: &str,
    (field, text): (&str, &str),
) -> ApiResult<String> {
    let name = |of: &str| {
        if of == field {
            text.to_string()
        } else {
            String::new()
        }
    };
    let (first_name, last_name) = (name("first_name"), name("last_name"));
    let (email, sys) = ("n@example.com".to_string(), Caller::system(None));
    let me = Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    };
    match way {
        "new" => {
            let password = "long enough pass".into();
            let roles = vec![];
            let new = NewUser {
                email,
                password,
                first_name,
                last_name,
                roles,
            };
            s.users.create(new, &sys).await
        }
        "invite" => {
            let roles = vec![];
            let new = Invite {
                email,
                first_name,
                last_name,
                roles,
            };
            s.users.invite(new, &sys).await
        }
        _ => {
            let patch = UserPatch {
                first_name: Some(first_name),
                last_name: Some(last_name),
                ..Default::default()
            };
            let who = if way == "own" { &me } else { &sys };
            s.users.update("e", &patch, who).await.map(|_| "e".into())
        }
    }
}

#[tokio::test]
async fn the_last_superuser_stays() {
    let (s, f) = services(snap());
    f.users.add(user("a", "a@example.com"), &["admin"]);
    let sys = Caller::system(None);
    let demote = UserPatch {
        roles: Some(vec!["editor".into()]),
        ..Default::default()
    };
    // The refusal names the field of the change: the roles (issue #508).
    let refused = s.users.update("a", &demote, &sys).await;
    assert_eq!(refused, Err(last_administrator_at("roles")));
    let suspend = UserPatch {
        status: Some("suspended".into()),
        ..Default::default()
    };
    assert!(s.users.update("a", &suspend, &sys).await.is_err());
    let archive = UserPatch {
        status: Some("archived".into()),
        ..Default::default()
    };
    // The refusal says why, the last active administrator, and names the status (issue #508).
    let refused = s.users.update("a", &archive, &sys).await;
    assert!(refused
        .as_ref()
        .is_err_and(|e| e.to_string().contains("administrator")));
    assert_eq!(refused, Err(last_administrator_at("status")));
    assert!(s.users.delete("a", &sys).await.is_err());
    f.users.add(user("b", "b@example.com"), &["admin"]);
    assert!(s.users.delete("a", &sys).await.is_ok());
}

#[tokio::test]
async fn people_may_only_change_themselves() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    f.users.add(user("o", "o@example.com"), &["editor"]);
    let me = Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    };
    let rename = UserPatch {
        first_name: Some("Erin".into()),
        ..Default::default()
    };
    assert!(s.users.update("e", &rename, &me).await.is_ok());
    let after = s
        .users
        .find("e")
        .await
        .ok()
        .map(|u| (u.user.first_name, u.user.status));
    assert_eq!(after, Some(("Erin".into(), "active".into())));
    assert!(matches!(
        s.users.update("o", &rename, &me).await,
        Err(ApiError::Forbidden)
    ));
}

#[tokio::test]
async fn the_list_is_sorted_and_bad_keys_are_refused() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    for (id, email, status) in [
        ("a", "zed@example.com", "active"),
        ("b", "amy@example.com", "suspended"),
        ("c", "Bob@example.com", "active"),
    ] {
        let mut u = user(id, email);
        u.status = status.into();
        f.users.add(u, &[]);
    }
    let emails = |sort: &[&str]| {
        let sort: Vec<String> = sort.iter().map(|s| s.to_string()).collect();
        let s = &s;
        let sys = &sys;
        async move {
            s.users
                .list(&sort, sys)
                .await
                .map(|l| l.into_iter().map(|u| u.user.email).collect::<Vec<_>>())
        }
    };
    assert_eq!(
        emails(&[]).await.unwrap(),
        ["zed@example.com", "amy@example.com", "Bob@example.com"]
    );
    assert_eq!(
        emails(&["email"]).await.unwrap(),
        ["amy@example.com", "Bob@example.com", "zed@example.com"]
    );
    assert_eq!(
        emails(&["-email"]).await.unwrap(),
        ["zed@example.com", "Bob@example.com", "amy@example.com"]
    );
    assert_eq!(
        emails(&["status", "-email"]).await.unwrap()[0],
        "zed@example.com"
    );
    assert!(matches!(
        emails(&["token"]).await,
        Err(ApiError::InvalidQuery(_))
    ));
    assert!(matches!(
        s.users.list(&[], &Caller::anon()).await,
        Err(ApiError::Forbidden)
    ));
}

#[tokio::test]
async fn user_changes_are_announced_after_the_commit() {
    let (s, _f) = services(snap());
    let sys = Caller::system(None);
    let mut events = s.ctx.events.subscribe();
    let new = NewUser {
        email: "e@x.io".into(),
        password: "long enough pass".into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![],
    };
    let id = s.users.create(new, &sys).await.unwrap_or_default();
    let patch = UserPatch {
        first_name: Some("E".into()),
        ..Default::default()
    };
    s.users.update(&id, &patch, &sys).await.ok();
    // A refused change announces nothing.
    assert!(s.users.delete(&id, &Caller::anon()).await.is_err());
    s.users.delete(&id, &sys).await.ok();
    let mut names = vec![];
    for _ in 0..3 {
        if let Some(e) = next_event(&mut events).await {
            assert_eq!(e.data["id"], id.as_str());
            names.push(e.name.clone());
        }
    }
    assert_eq!(names, ["user.created", "user.updated", "user.deleted"]);
}
