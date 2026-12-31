//! The wire shapes of `headla-wire` against what the server really answers (issue #205): for each endpoint the answer is read as the
//! shape and written back, and the JSON is the one the server sent. A field the server adds and the shape does not know, or a
//! field the shape would write that the server did not send, fails here, so the admin (which reads only these shapes) and the server
//! cannot drift apart. The recorded answers inside the wire crate hold the shapes alone; this holds them to the running server.

mod common;

use common::{access_token, send, Services};
use headla_core::Caller;
use headla_testkit::{with_env, ADMIN_PW};
use headla_wire::access::{AccessPolicy, Grant, Policy, Role};
use headla_wire::activity::Entry;
use headla_wire::answer::Answer;
use headla_wire::auth::{AccessToken, Enrollment, Message, Method, Session, TwoFactorStatus};
use headla_wire::auth_body::{Forgot, Login};
use headla_wire::items::{CountRow, Item};
use headla_wire::model::{Collection, Field, Index, Relation, Renamed, SqlPreview};
use headla_wire::settings::{Health, ServerInfo, Settings};
use headla_wire::tokens::{ApiToken, NewToken, SetupStatus};
use headla_wire::users::{Me, User};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

/// Ask for `uri` as the administrator, read the whole answer as `Answer<T>` and write it back: the same JSON.
async fn same<T: Serialize + DeserializeOwned>(s: &Services, token: &str, uri: &str) -> T {
    let got = send(s, "GET", uri, Some(token), Value::Null).await;
    assert_eq!(got.status, 200, "{uri}: {:?}", got.body);
    let shape: Answer<T> = serde_json::from_value(got.body.clone())
        .unwrap_or_else(|e| panic!("{uri} is not the shape: {e}: {}", got.body));
    let again = serde_json::to_value(&shape).unwrap_or(Value::Null);
    assert_eq!(
        again, got.body,
        "{uri}: the shape writes what the server wrote"
    );
    shape.data
}

#[tokio::test]
async fn the_answers_of_roles_grants_and_policies_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let roles: Vec<Role> = same(&s, &admin, "/roles").await;
        assert!(roles.iter().any(|r| r.built_in) && roles.iter().any(|r| !r.users.is_empty()));
        let _: Role = same(&s, &admin, &format!("/roles/{}", roles[0].id)).await;
        let made = s
            .roles
            .create_access_policy("Reviewing", "", &Caller::system(None))
            .await;
        let id = made.unwrap_or_else(|e| panic!("{e:?}")).policy.id;
        let sys = Caller::system(None);
        let linked = s.roles.attach_access_policy("editor", &id, &sys).await;
        assert_eq!(linked, Ok(()));
        let editor: Role = same(&s, &admin, "/roles/editor").await;
        assert_eq!(editor.access_policies, [id]);
        let listed: Vec<AccessPolicy> = same(&s, &admin, "/access-policies").await;
        let one: AccessPolicy =
            same(&s, &admin, &format!("/access-policies/{}", listed[0].id)).await;
        assert_eq!(listed, [one]);
        let grants: Vec<Grant> = same(&s, &admin, "/permissions").await;
        assert!(
            grants.iter().any(|g| g.columns.is_some())
                && grants.iter().any(|g| g.columns.is_none())
        );
        let policies: Vec<Policy> = same(&s, &admin, "/policies").await;
        assert!(policies.iter().any(|p| p.using.is_some()));
    })
    .await;
}

#[tokio::test]
async fn the_answers_of_users_and_activity_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let me: Me = same(&s, &admin, "/users/me").await;
        assert_eq!(me.user.address(), "admin@example.com");
        assert!(me.superuser && me.can_manage.schema && me.can_manage.jobs);
        let users: Vec<User> = same(&s, &admin, "/users").await;
        assert!(users.len() >= 3 && users.iter().any(|u| !u.held().is_empty()));
        let one: User = same(&s, &admin, &format!("/users/{}", me.user.id)).await;
        assert_eq!(one, me.user);
        let sessions: Vec<Session> =
            same(&s, &admin, &format!("/users/{}/sessions", me.user.id)).await;
        assert!(sessions.iter().any(|x| x.current), "{sessions:?}");
        let mine: Vec<Session> = same(&s, &admin, "/auth/sessions").await;
        assert!(!mine.is_empty());
        let entries: Vec<Entry> = same(&s, &admin, "/activity?limit=20").await;
        assert!(!entries.is_empty());
        let _: Vec<Entry> = same(&s, &admin, "/activity?limit=5&sort=-id&action=login").await;
    })
    .await;
}

#[tokio::test]
async fn the_answers_of_settings_and_the_server_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let all: Settings = same(&s, &admin, "/settings").await;
        assert!(all.other.is_empty(), "{:?}", all.other);
        assert!(all.smtp_port.is_some() && all.session_idle_hours.is_some());
        let public = send(&s, "GET", "/settings", None, Value::Null).await;
        let shape: Answer<Settings> = serde_json::from_value(public.body.clone()).unwrap();
        assert_eq!(serde_json::to_value(&shape).unwrap(), public.body);
        assert!(shape.data.project_name.is_some() && shape.data.password_min_length.is_none());
        let info: ServerInfo = same(&s, &admin, "/server/info").await;
        assert!(!info.project.project_name.is_empty());
        assert!(info.version.is_some() && info.storage.is_some() && info.cache.is_some());
        let health = send(&s, "GET", "/server/health", None, Value::Null).await;
        let shape: Health = serde_json::from_value(health.body.clone()).unwrap();
        assert_eq!(serde_json::to_value(&shape).unwrap(), health.body);
    })
    .await;
}

#[tokio::test]
async fn the_answers_of_the_data_model_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let made = send(
            &s,
            "POST",
            "/indexes/articles",
            Some(&admin),
            serde_json::json!({"fields": ["status", "title"]}),
        )
        .await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let collections: Vec<Collection> = same(&s, &admin, "/collections").await;
        assert!(collections.iter().any(|c| !c.meta.is_single));
        assert!(collections.iter().any(|c| !c.indexes.is_empty()));
        let listed: Vec<Index> = same(&s, &admin, "/indexes/articles").await;
        assert_eq!(listed.len(), 1);
        let name = collections[0].collection.clone();
        let _: Collection = same(&s, &admin, &format!("/collections/{name}")).await;
        let fields: Vec<Field> = same(&s, &admin, "/fields").await;
        assert!(fields.iter().any(|f| f.meta.kind.is_some()), "a relation or automatic field");
        assert!(fields.iter().any(|f| f.meta.options.is_some()), "a field with choices");
        let _: Vec<Field> = same(&s, &admin, &format!("/fields/{name}")).await;
        let relations: Vec<Relation> = same(&s, &admin, "/relations").await;
        assert!(!relations.is_empty());
        let preview = send(
            &s,
            "POST",
            "/collections?preview=true",
            Some(&admin),
            serde_json::json!({"collection": "shape_probe", "meta": {"icon": "", "color": "", "description": "", "is_single": false}, "fields": []}),
        )
        .await;
        assert_eq!(preview.status, 200, "{:?}", preview.body);
        let sql: Answer<SqlPreview> = serde_json::from_value(preview.body.clone()).unwrap();
        assert!(!sql.data.sql.is_empty());
        assert_eq!(serde_json::to_value(&sql).unwrap(), preview.body);
        let rename = send(
            &s,
            "POST",
            &format!("/collections/{name}/rename?preview=true"),
            Some(&admin),
            serde_json::json!({"to": "shape_probe_renamed", "alias_days": 7}),
        )
        .await;
        assert_eq!(rename.status, 200, "{:?}", rename.body);
        let shape: Answer<Renamed> = serde_json::from_value(rename.body.clone()).unwrap();
        assert_eq!(serde_json::to_value(&shape).unwrap(), rename.body);
    })
    .await;
}

#[tokio::test]
async fn the_answers_of_items_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let collections: Vec<Collection> = same(&s, &admin, "/collections").await;
        let name = collections
            .iter()
            .find(|c| !c.meta.is_single)
            .map(|c| c.collection.clone())
            .unwrap_or_default();
        let items: Vec<Item> = same(
            &s,
            &admin,
            &format!("/items/{name}?limit=5&count=all,matching"),
        )
        .await;
        assert!(items.iter().all(|i| i.id().is_some()), "{items:?}");
        let one: Item = same(
            &s,
            &admin,
            &format!("/items/{name}/{}", items[0].id().unwrap_or_default()),
        )
        .await;
        assert_eq!(one.id(), items[0].id());
        let counted: Vec<CountRow> =
            same(&s, &admin, &format!("/items/{name}?aggregate[count]=*")).await;
        assert_eq!(counted.len(), 1);
    })
    .await;
}

/// Send `body` as `token` and read the whole answer as `Answer<T>` and back: the same JSON.
async fn sent<T: Serialize + DeserializeOwned>(
    s: &Services,
    (method, uri): (&str, &str),
    token: Option<&str>,
    body: impl Serialize,
) -> (u16, Option<T>) {
    let body = serde_json::to_value(body).unwrap_or(Value::Null);
    let got = send(s, method, uri, token, body).await;
    let Ok(shape) = serde_json::from_value::<Answer<T>>(got.body.clone()) else {
        return (got.status, None);
    };
    assert_eq!(
        serde_json::to_value(&shape).unwrap_or(Value::Null),
        got.body,
        "{uri}"
    );
    (got.status, Some(shape.data))
}

#[tokio::test]
async fn the_answers_of_sign_in_the_account_and_tokens_are_the_wire_shapes() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let login = Login {
            email: "admin@example.com".into(),
            password: ADMIN_PW.into(),
            remember: Some(true),
            ..Login::default()
        };
        let (status, tokens) = sent::<AccessToken>(&s, ("POST", "/auth/login"), None, &login).await;
        assert_eq!(status, 200);
        let tokens = tokens.unwrap_or_default();
        assert!(
            tokens.refresh_token.is_some(),
            "a script gets the refresh token in the answer"
        );
        let admin = tokens.access_token;
        let methods: Vec<Method> = same(&s, &admin, "/auth/methods").await;
        assert!(methods.iter().any(|m| m.id == "password"));
        let status: TwoFactorStatus = same(&s, &admin, "/auth/2fa").await;
        assert!(!status.enabled);
        let (code, enrollment) = sent::<Enrollment>(
            &s,
            ("POST", "/auth/2fa/setup"),
            Some(&admin),
            serde_json::json!({}),
        )
        .await;
        assert_eq!(code, 200);
        assert!(enrollment.is_some_and(|e| e.uri.starts_with("otpauth://")));
        let forgot = Forgot {
            email: "nobody@example.com".into(),
        };
        let (code, message) =
            sent::<Message>(&s, ("POST", "/auth/password/forgot"), None, &forgot).await;
        assert_eq!(code, 202);
        assert!(message.is_some_and(|m| !m.message.is_empty()));
        let (_, setup) = sent::<SetupStatus>(&s, ("GET", "/setup"), None, Value::Null).await;
        assert!(setup.is_some_and(|x| !x.needed && x.password_min_length > 0));
        let roles: Vec<Role> = same(&s, &admin, "/roles").await;
        let made = NewToken {
            name: "shape probe".into(),
            role: roles
                .iter()
                .find(|r| !r.built_in)
                .map(|r| r.id.clone())
                .unwrap_or_default(),
            expires: None,
        };
        let (code, token) = sent::<ApiToken>(&s, ("POST", "/tokens"), Some(&admin), &made).await;
        assert_eq!(code, 201);
        assert!(
            token.is_some_and(|t| t.secret.is_some()),
            "the secret is in the answer that makes it"
        );
        let listed: Vec<ApiToken> = same(&s, &admin, "/tokens").await;
        assert!(listed
            .iter()
            .any(|t| t.name == "shape probe" && t.secret.is_none()));
    })
    .await;
}
