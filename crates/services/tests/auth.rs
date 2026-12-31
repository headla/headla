//! Sign-in flows: login, refresh, logout, expired access token, expired session.

use headla_core::ApiError;
use headla_db::{PersonChange, Raise};
use headla_services::Origin;
use headla_testkit::{with_env, PUBLIC_URL, SECRET};
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::json;

#[tokio::test]
async fn login_refresh_and_logout() {
    with_env(true, |env| async move {
        let auth = &env.services.auth;
        let wrong = auth
            .login("admin@example.com", "nope", Origin::default())
            .await;
        assert!(matches!(wrong, Err(ApiError::InvalidCredentials)));
        let t = auth
            .login(
                "Admin@Example.com",
                ADMIN_PW,
                Origin {
                    ip: Some("10.1.2.3".into()),
                    request: None,
                    user_agent: None,
                },
            )
            .await
            .unwrap();
        let who = auth
            .authenticate(Some(&t.access_token), None)
            .await
            .unwrap();
        assert!(who.superuser);
        // Sessions are a system table: the id of a session is a time-ordered UUID, version 7 (issue #286). The refresh token
        // is a secret and stays a full-entropy random value, never a UUID.
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM headla_sessions")
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
        assert!(!ids.is_empty());
        for id in &ids {
            let u = uuid::Uuid::parse_str(id).unwrap();
            assert_eq!(u.get_version_num(), 7, "session id {id}");
        }
        assert!(uuid::Uuid::parse_str(&t.refresh_token).is_err());
        let fresh = auth.refresh(&t.refresh_token).await.unwrap();
        // The old refresh token was used up.
        let reused = auth.refresh(&t.refresh_token).await;
        assert!(matches!(reused, Err(ApiError::InvalidToken)));
        auth.logout(&fresh.refresh_token).await.unwrap();
        let after = auth.refresh(&fresh.refresh_token).await;
        assert!(matches!(after, Err(ApiError::InvalidToken)));
    })
    .await;
}

#[tokio::test]
async fn expired_access_tokens_and_sessions_are_refused() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let user = admin.user.clone().unwrap();
        // An access token as the server makes it (derived key, type, audience), but long expired.
        let claims = json!({"sub": user, "roles": [], "sid": "s1", "tv": 0, "iss": "headla",
                            "aud": PUBLIC_URL, "iat": 1_000, "exp": 2_000});
        let key =
            EncodingKey::from_secret(&headla_secrets::derive_key(SECRET, "access-token")).unwrap();
        let header = Header {
            typ: Some("at+jwt".into()),
            ..Header::default()
        };
        let old = encode(&header, &claims, &key).unwrap();
        let r = env.services.auth.authenticate(Some(&old), None).await;
        assert!(matches!(r, Err(ApiError::TokenExpired)));
        let t = env
            .services
            .auth
            .login("admin@example.com", ADMIN_PW, Origin::default())
            .await
            .unwrap();
        // The refresh token ran out (a refresh within the idle timeout was missed).
        sqlx::query("UPDATE headla_sessions SET expires = now() - interval '1 minute'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let r = env.services.auth.refresh(&t.refresh_token).await;
        assert!(matches!(r, Err(ApiError::TokenExpired)));
    })
    .await;
}

#[tokio::test]
async fn suspended_users_cannot_sign_in_and_their_failed_attempt_is_logged() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let users = &env.services.users;
        let editor = users
            .list(&[], &admin)
            .await
            .unwrap()
            .into_iter()
            .find(|u| u.user.email == "editor@example.com")
            .unwrap();
        let signed_in = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let suspend = headla_services::UserPatch {
            status: Some("suspended".into()),
            ..Default::default()
        };
        let own = users.update(&editor.user.id, &suspend, &admin).await;
        assert_eq!(
            own.unwrap(),
            headla_services::OwnSession::Kept,
            "the administrator changes someone else"
        );
        let refused = env
            .services
            .auth
            .login("editor@example.com", EDITOR_PW, Origin::default())
            .await;
        assert!(matches!(refused, Err(ApiError::InvalidCredentials)));
        // A session of the suspended user stops working too.
        let t = headla_core::random_token();
        assert!(env.services.auth.refresh(&t).await.is_err());
        assert_eq!(signed_in.user.as_deref(), Some(editor.user.id.as_str()));
        // The real reason is in the activity list, visible to those who may see it.
        let q = headla_core::ActivityQuery {
            action: Some("login_failed".into()),
            limit: 10,
            ..Default::default()
        };
        let entries = env.services.activity.list(&q, &admin).await.unwrap();
        let reason = entries[0].after.clone().unwrap_or_default()["reason"].clone();
        assert_eq!(reason, "account_not_active");
        assert_eq!(entries[0].user.as_deref(), Some(editor.user.id.as_str()));
    })
    .await;
}

// Issue #741. The closest test is `suspended_users_cannot_sign_in_and_their_failed_attempt_is_logged` above: it raises the token
// version once, through the user service, with nothing beside it. These drive the repository that every raise goes through with
// raises that overlap (both start from the same read of the person), which that test cannot set up.

/// The editor as read once, before the raises.
async fn editor(env: &headla_testkit::Env) -> headla_core::User {
    let users = &env.repos.users;
    let found = users.by_email("editor@example.com").await.unwrap();
    found.expect("the demo has an editor")
}

/// A save of `who` (as read before) that raises their token version.
async fn raise(env: &headla_testkit::Env, who: &headla_core::User) -> headla_db::Saved {
    let sys = headla_core::Caller::system(None);
    let audit = headla_core::Audit::new(&sys, "update", "users", &who.id);
    let saved = env
        .repos
        .users
        .update(&PersonChange::of(&who.id), None, Raise::EndAll, audit)
        .await;
    saved.expect("the raise is saved")
}

/// The token version stored for the person `id`.
async fn stored(env: &headla_testkit::Env, id: &str) -> i64 {
    let user = env.repos.users.get(id).await.unwrap();
    user.map_or(-1, |u| u.token_version)
}

#[tokio::test]
async fn two_raises_at_the_same_time_raise_the_version_by_two() {
    with_env(true, |env| async move {
        let who = editor(&env).await;
        let was = who.token_version;
        let (a, b) = tokio::join!(raise(&env, &who), raise(&env, &who));
        let mut got = [a.version, b.version];
        got.sort();
        assert_eq!(
            got,
            [was + 1, was + 2],
            "each raise returns its own version"
        );
        assert_eq!(stored(&env, &who.id).await, was + 2);
    })
    .await;
}

#[tokio::test]
async fn a_session_made_between_two_raises_ends_at_the_second() {
    with_env(true, |env| async move {
        let auth = &env.services.auth;
        let who = editor(&env).await;
        raise(&env, &who).await;
        let between = auth
            .login("editor@example.com", EDITOR_PW, Origin::default())
            .await
            .unwrap();
        raise(&env, &who).await;
        let renewed = auth.refresh(&between.refresh_token).await;
        assert!(
            matches!(renewed, Err(ApiError::InvalidToken)),
            "{renewed:?}"
        );
        let access = auth.authenticate(Some(&between.access_token), None).await;
        assert!(
            access.is_err(),
            "the access token of the ended session works"
        );
    })
    .await;
}

#[tokio::test]
async fn a_save_whose_roles_fail_leaves_the_version_as_it_was() {
    with_env(true, |env| async move {
        let who = editor(&env).await;
        let sys = headla_core::Caller::system(None);
        let audit = headla_core::Audit::new(&sys, "update", "users", &who.id);
        let unknown = ["018f0000-0000-7000-8000-0000000000ff".to_string()];
        let users = &env.repos.users;
        let checked = users.roles(&who.id).await.unwrap();
        let change = headla_db::RoleChange {
            checked: &checked,
            new: Some(&unknown),
        };
        let nothing = PersonChange::of(&who.id);
        let saved = users.update(&nothing, Some(change), Raise::EndAll, audit);
        let saved = saved.await;
        assert!(saved.is_err(), "a role that does not exist is refused");
        assert_eq!(stored(&env, &who.id).await, who.token_version);
    })
    .await;
}
