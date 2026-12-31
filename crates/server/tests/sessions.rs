//! Sessions and passwords through the real router and PostgreSQL (OWASP ASVS V3): changing a
//! password ends the other sessions' refresh AND access tokens and keeps the current one; an
//! administrator's password reset or suspension ends every session; people list and end
//! their sessions.

mod common;

use common::{code, login, me, refresh, send, sign_in, CHROME, FIREFOX};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::json;
use std::sync::Arc;

const NEW_PASSWORD: &str = "a different one 42";

/// The id of the person signed in with `access`.
async fn id_of(s: &common::Services, access: &str) -> String {
    let who = me(s, access).await.body["data"]["id"].clone();
    who.as_str().unwrap_or("").to_string()
}

/// The administrator and the editor signed in with Firefox, and the id of the editor.
async fn admin_and_editor(s: &common::Services) -> (common::Signed, common::Signed, String) {
    let admin = sign_in(s, "admin@example.com", ADMIN_PW, FIREFOX).await;
    let editor = sign_in(s, "editor@example.com", EDITOR_PW, FIREFOX).await;
    let id = id_of(s, &editor.access).await;
    (admin, editor, id)
}

/// Both sessions are over: neither access token nor refresh token is taken any more.
async fn both_ended(s: &common::Services, sessions: [&common::Signed; 2]) {
    for t in sessions {
        assert_eq!(me(s, &t.access).await.status, 401);
        assert_eq!(refresh(s, &t.refresh).await.status, 401);
    }
}

#[tokio::test]
async fn changing_a_password_ends_the_other_session_but_not_this_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
        let other = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
        assert_eq!(me(&s, &other.access).await.status, 200);

        let body = json!({"current_password": EDITOR_PW, "new_password": NEW_PASSWORD});
        let done = send(
            &s,
            "POST",
            "/auth/password/change",
            Some(&mine.access),
            body,
        )
        .await;
        assert_eq!(done.status, 200, "{}", done.body);
        let new_access = done.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();

        // The other session: refresh token deleted, access token refused.
        let r = refresh(&s, &other.refresh).await;
        assert_eq!((r.status, code(&r)), (401, json!("INVALID_TOKEN")));
        let a = me(&s, &other.access).await;
        assert_eq!((a.status, code(&a)), (401, json!("INVALID_TOKEN")));
        // This session: the new access token and the NEW refresh token work; the refresh token
        // from before the change (a re-authentication) does not (ASVS 5.0.0 V7.2.4).
        assert_eq!(me(&s, &new_access).await.status, 200);
        assert_eq!(refresh(&s, &mine.refresh).await.status, 401);
        let new_refresh = done.body["data"]["refresh_token"].as_str().unwrap_or("");
        assert_ne!(new_refresh, mine.refresh);
        assert_eq!(refresh(&s, new_refresh).await.status, 200);
        // The access token from before the change is refused too (the raised version).
        assert_eq!(me(&s, &mine.access).await.status, 401);
        // The old password stopped, the new one signs in.
        assert_eq!(login(&s, "editor@example.com", EDITOR_PW).await.status, 401);
        assert_eq!(
            login(&s, "editor@example.com", NEW_PASSWORD).await.status,
            200
        );
    })
    .await;
}

#[tokio::test]
async fn a_wrong_current_password_or_a_weak_new_one_changes_nothing() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, FIREFOX).await;
        let other = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
        let change = |current: &'static str, new: &'static str| {
            let s = s.clone();
            let token = mine.access.clone();
            async move {
                let body = json!({"current_password": current, "new_password": new});
                send(&s, "POST", "/auth/password/change", Some(&token), body).await
            }
        };
        let wrong = change("not my password", NEW_PASSWORD).await;
        assert_eq!(wrong.status, 400, "{}", wrong.body);
        assert_eq!(wrong.body["errors"][0]["field"], "current_password");
        for weak in ["short", "password1234", "aaaaaaaaaaaa", "123456789012"] {
            let r = change(EDITOR_PW, weak).await;
            assert_eq!(r.status, 400, "{weak}: {}", r.body);
            assert_eq!(r.body["errors"][0]["field"], "password", "{weak}");
        }
        assert_eq!(
            me(&s, &other.access).await.status,
            200,
            "nobody was signed out"
        );
        let anon = send(&s, "POST", "/auth/password/change", None, json!({})).await;
        assert_eq!(anon.status, 403);
    })
    .await;
}

#[tokio::test]
async fn an_administrators_password_reset_ends_every_session_of_the_person() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (admin, a, id) = admin_and_editor(&s).await;
        let b = sign_in(&s, "editor@example.com", EDITOR_PW, CHROME).await;
        let patch = json!({"password": NEW_PASSWORD});
        let r = send(
            &s,
            "PATCH",
            &format!("/users/{id}"),
            Some(&admin.access),
            patch,
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
        both_ended(&s, [&a, &b]).await;
        assert_eq!(
            me(&s, &admin.access).await.status,
            200,
            "the administrator stays"
        );
        assert_eq!(
            login(&s, "editor@example.com", NEW_PASSWORD).await.status,
            200
        );
    })
    .await;
}

#[tokio::test]
async fn suspending_a_user_ends_every_session_and_a_new_activation_does_not_revive_them() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let a = sign_in(&s, "author@example.com", AUTHOR_PW, FIREFOX).await;
        let b = sign_in(&s, "author@example.com", AUTHOR_PW, CHROME).await;
        let id = id_of(&s, &a.access).await;
        let status = |v: &'static str| {
            let (s, token, id) = (s.clone(), admin.access.clone(), id.clone());
            async move {
                let patch = json!({"status": v});
                send(&s, "PATCH", &format!("/users/{id}"), Some(&token), patch).await
            }
        };
        assert_eq!(status("suspended").await.status, 200);
        both_ended(&s, [&a, &b]).await;
        assert_eq!(status("active").await.status, 200);
        for t in [&a, &b] {
            assert_eq!(me(&s, &t.access).await.status, 401, "old tokens stay dead");
        }
        assert_eq!(login(&s, "author@example.com", AUTHOR_PW).await.status, 200);
    })
    .await;
}

// Issue #574. The closest test is `an_administrators_password_reset_ends_every_session_of_the_person` above; it sets up the same
// sessions and PATCH, but for a password, and a role change also needs the name-only and own-roles cases, so they stand alone.
#[tokio::test]
async fn a_change_of_roles_ends_every_session_of_the_person_and_a_change_of_name_does_not() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (admin, a, id) = admin_and_editor(&s).await;
        let path = format!("/users/{id}");
        let renamed = send(
            &s,
            "PATCH",
            &path,
            Some(&admin.access),
            json!({"first_name": "Eda"}),
        )
        .await;
        assert_eq!(renamed.status, 200, "{}", renamed.body);
        assert!(
            renamed.body["data"].get("session").is_none(),
            "no tokens for someone else"
        );
        let a = common::Signed {
            refresh: refresh(&s, &a.refresh).await.body["data"]["refresh_token"]
                .as_str()
                .unwrap_or("")
                .into(),
            access: a.access,
        };
        assert!(
            !a.refresh.is_empty(),
            "a change of name leaves the session renewing"
        );
        let roles = json!({"roles": ["editor", "administrator"]});
        let r = send(&s, "PATCH", &path, Some(&admin.access), roles).await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert!(r.body["data"].get("session").is_none(), "{}", r.body);
        let refused = refresh(&s, &a.refresh).await;
        assert_eq!(
            (refused.status, code(&refused)),
            (401, json!("INVALID_TOKEN"))
        );
        assert_eq!(
            me(&s, &a.access).await.status,
            401,
            "the old access token is refused"
        );
        assert_eq!(
            me(&s, &admin.access).await.status,
            200,
            "the administrator stays"
        );
    })
    .await;
}

#[tokio::test]
async fn a_person_who_changes_their_own_roles_gets_new_tokens_in_the_answer() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mine = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let other = sign_in(&s, "admin@example.com", ADMIN_PW, CHROME).await;
        let roles = json!({"roles": ["administrator", "editor"]});
        let r = send(&s, "PATCH", "/users/me", Some(&mine.access), roles).await;
        assert_eq!(r.status, 200, "{}", r.body);
        let session = &r.body["data"]["session"];
        let text = |k: &str| session[k].as_str().unwrap_or("").to_string();
        let (access, renewing) = (text("access_token"), text("refresh_token"));
        assert_eq!(me(&s, &access).await.status, 200, "{}", r.body);
        assert_ne!(renewing, mine.refresh);
        assert_eq!(
            refresh(&s, &renewing).await.status,
            200,
            "the new refresh token renews"
        );
        for t in [&mine, &other] {
            assert_eq!(
                refresh(&s, &t.refresh).await.status,
                401,
                "an old refresh token does not"
            );
            assert_eq!(
                me(&s, &t.access).await.status,
                401,
                "an old access token is refused"
            );
        }
    })
    .await;
}
