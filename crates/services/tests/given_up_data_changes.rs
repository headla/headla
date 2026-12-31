//! Changes that need no rebuild of the database policies and whose client goes away right after the save (issue #1886): a rename and a
//! person who is created, deleted or signs up with a provider (issue #1917). The permissions of the process are those of the saved change all the same.
//!
//! The closest tests are those of `given_up_changes.rs` (a detached access policy, a changed role, a role taken from a person). They
//! cannot be extended: that file is at the limit of 300 lines, and these have another `Change` and other services to call.

use headla_access::Access;
use headla_core::model::rename::Change;
use headla_core::Caller;
use headla_services::auth::providers::{Intent, Params, ProviderChange};
use headla_services::{NewUser, Origin, RenameRequest, Services};
use headla_testkit::provider_server::{FakeProvider, Person};
use headla_testkit::{with_env, Env, EDITOR_PW};

#[tokio::test]
async fn a_rename_reaches_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let renamed = async |s: &Services| {
            let change = Change::Collection {
                old: "articles".into(),
                new: "stories".into(),
            };
            let request = RenameRequest { alias_days: 0 };
            s.schema
                .rename(change, request, &Caller::system(None))
                .await
        };
        env.reaches_the_permissions(renamed, |a| a.collection("stories").is_some())
            .await;
    })
    .await;
}

#[tokio::test]
async fn a_created_person_reaches_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let created = async |s: &Services| {
            let new = NewUser {
                email: "fresh@example.com".into(),
                password: "fixture-key-uniform-8846".into(),
                first_name: "Fresh".into(),
                last_name: "Person".into(),
                roles: vec!["editor".into()],
            };
            s.users.create(new, &Caller::system(None)).await
        };
        let before = env
            .services
            .ctx
            .access()
            .await
            .unwrap()
            .snap
            .user_roles
            .len();
        let new = move |a: &Access| a.snap.user_roles.len() > before;
        env.reaches_the_permissions(created, new).await;
    })
    .await;
}

#[tokio::test]
async fn a_deleted_person_leaves_the_permissions_when_its_client_goes_away() {
    with_env(true, |env| async move {
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let id = editor.user.unwrap();
        let deleted = async |s: &Services| s.users.delete(&id, &Caller::system(None)).await;
        let gone = |a: &Access| !a.snap.user_roles.iter().any(|r| r.user_id == id);
        env.reaches_the_permissions(deleted, gone).await;
    })
    .await;
}

/// Google is `idp`, and whoever signs in with it for the first time gets an account with the role "editor".
async fn sign_up_with(env: &Env, idp: &FakeProvider) {
    let change = ProviderChange {
        enabled: Some(true),
        client_id: Some("client-1".into()),
        client_secret: Some("fixture-provider-lima-2207".into()),
        issuer: Some(idp.base().into()),
        signup_enabled: Some(true),
        signup_role: Some("editor".into()),
        ..ProviderChange::default()
    };
    let sys = Caller::system(None);
    let saved = env.services.auth.save_provider(&sys, "google", &change);
    saved.await.unwrap();
}

#[tokio::test]
async fn a_person_who_signs_up_with_a_provider_reaches_the_permissions_when_their_client_goes_away()
{
    with_env(true, |env| async move {
        let idp = FakeProvider::start().await.unwrap();
        idp.sign_in_as(Person::new("fresh-1", "fresh@example.com"));
        sign_up_with(&env, &idp).await;
        let before = env.services.ctx.access().await.unwrap();
        let before = before.snap.user_roles.len();
        let signed_up = async |s: &Services| {
            let begun = s.auth.begin_provider("google", Intent::SignIn, None, false);
            let begun = begun.await?;
            let back = idp.approve(&begun.url).unwrap();
            let (_, query) = back.split_once("?code=").unwrap();
            let (code, state) = query.split_once("&state=").unwrap();
            let params = Params {
                code: code.into(),
                state: state.into(),
                ..Params::default()
            };
            let from = Origin::default();
            let done = s
                .auth
                .finish_provider("google", (&params, &begun.binding), from);
            done.await.map(|_| ())
        };
        let new = move |a: &Access| a.snap.user_roles.len() > before;
        env.reaches_the_permissions(signed_up, new).await;
    })
    .await;
}
