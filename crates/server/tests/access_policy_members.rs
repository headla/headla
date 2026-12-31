//! Nobody can hold an access policy (issue #1118), through the real router and PostgreSQL: every place of the API that takes a role
//! refuses the id of a policy, and a membership written past the API gives nothing.
//!
//! Closest existing test: `a_person_without_grants_reads_what_the_public_reads` in `public_role.rs`. It cannot be extended: its
//! person holds a role, and that file is about the public role. The routes of the policies are in `access_policies.rs`.

mod common;

use common::policies::with_policy;
use common::{send, token};
use headla_core::Caller;
use headla_services::NewUser;
use headla_testkit::with_env;
use serde_json::{json, Value};

/// Neither to a person, new or invited, nor to an API token: each of them names a role. (Grants and row rules take a policy since issue
/// #1182: `access_policy_grants.rs`.)
#[tokio::test]
async fn a_policy_cannot_be_given_to_a_person_as_a_role() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let users = send(&s, "GET", "/users", Some(&admin), Value::Null).await;
        let list = users.body["data"].as_array().cloned().unwrap_or_default();
        let editor = list.iter().find(|u| u["email"] == "editor@example.com");
        let user = format!("/users/{}", editor.and_then(|u| u["id"].as_str()).unwrap_or(""));
        let person = json!({"email": "new@example.com", "password": "a new person 5518 here", "roles": [id]});
        for (method, uri, body) in [
            ("PATCH", user.as_str(), json!({"roles": [id]})),
            ("POST", "/users", person),
            ("POST", "/users/invite", json!({"email": "asked@example.com", "roles": [id]})),
            ("POST", "/tokens", json!({"name": "Script", "role": id})),
        ] {
            let a = send(&s, method, uri, Some(&admin), body).await;
            assert!((400..404).contains(&a.status), "{method} {uri}: {} {}", a.status, a.body);
            assert!(a.body.to_string().to_lowercase().contains("role"), "{uri}: {}", a.body);
        }
        let after = send(&s, "GET", &user, Some(&admin), Value::Null).await;
        assert_eq!(Some(&after.body["data"]["roles"]), editor.map(|u| &u["roles"]));
    })
    .await;
}

/// The policy has a grant to read every article and a person in its members, both written with SQL. The person still reads what
/// a person without a role reads, and no answer names the membership.
#[tokio::test]
async fn a_planted_membership_of_a_policy_gives_nothing() {
    with_env(true, |env| async move {
        let (s, admin, id) = with_policy(&env).await;
        let (email, pw) = ("nobody@example.com", "a person with no role 2290");
        let new = NewUser {
            email: email.into(),
            password: pw.into(),
            first_name: String::new(),
            last_name: String::new(),
            roles: vec![],
        };
        let user = s.users.create(new, &Caller::system(None)).await.unwrap();
        for sql in [
            "INSERT INTO headla_user_roles (role_id, user_id) VALUES ($1, $2)",
            "INSERT INTO headla_grants (role_id, collection, privilege) SELECT $1, c, 'select' FROM unnest(ARRAY['articles', 'headla:roles']) AS c WHERE $2 <> ''",
        ] {
            sqlx::query(sql).bind(&id).bind(&user).execute(&env.db.pool).await.unwrap();
        }
        // A saved change clears the cache and builds the database policies again, the planted grant among them.
        let sys = Caller::system(None);
        let saved = s.roles.set_grant("author", "articles", "delete", Some("allow"), None, &sys).await;
        assert!(saved.is_ok(), "{saved:?}");
        let snap = s.ctx.access().await.unwrap();
        assert!(snap.grants.iter().any(|g| g.role_id == id), "the plant is read");
        assert!(snap.roles_of(&user).is_empty(), "no membership of a policy");
        let person = token(&s, email, pw).await;
        let uri = "/items/articles?limit=-1&fields=id,status";
        let seen = send(&s, "GET", uri, Some(&person), Value::Null).await;
        let public = send(&s, "GET", uri, None, Value::Null).await;
        assert_eq!((seen.status, &seen.body["data"]), (200, &public.body["data"]));
        let refused = send(&s, "GET", "/roles", Some(&person), Value::Null).await;
        assert_eq!(refused.status, 403, "{}", refused.body);
        let shown = send(&s, "GET", &format!("/users/{user}"), Some(&admin), Value::Null).await;
        assert_eq!(shown.body["data"]["roles"], json!([]), "{}", shown.body);
    })
    .await;
}
