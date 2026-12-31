//! Issue #736, through the real router and PostgreSQL: `GET /roles` with no `sort` keeps the stored order (the administrators,
//! then the other roles by name), as it did before issue #546; `sort=kind,name` is what the admin asks for. Issue #239: the
//! names of the built-in roles, the help of a system field and a problem follow the language of the request.
//!
//! Closest existing test: `users_and_roles_are_sorted` in `crates/services/tests/settings.rs`. It cannot be extended: it calls the
//! service, not the API, and that file is at its size limit. Here the custom role "Aardvark" sorts before "Administrator" by
//! name but after it in the stored order, and the built-in roles move to the front only with `kind`.

mod common;

use common::{access_token, send, send_with, Services};
use headla_core::Caller;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::Value;
use std::sync::Arc;

/// The names of the roles `GET uri` lists, in its order.
async fn names(s: &Services, admin: &str, uri: &str) -> String {
    let r = send(s, "GET", uri, Some(admin), Value::Null).await;
    assert_eq!(r.status, 200, "{uri}: {}", r.body);
    let list = r.body["data"].as_array().cloned().unwrap_or_default();
    let names: Vec<&str> = list.iter().filter_map(|r| r["name"].as_str()).collect();
    names.join(", ")
}

#[tokio::test]
async fn roles_keep_the_stored_order_unless_a_sort_is_asked_for() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let made = s.roles.create("Aardvark", "", &Caller::system(None)).await;
        assert!(made.is_ok(), "{made:?}");
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // Issue #817 kept this order: the roles query dropped its dead comparison with the old ids
        // `anon` and `authenticated` (roles have UUID ids), and the public roles stay among the others.
        assert_eq!(
            names(&s, &admin, "/roles").await,
            "Administrator, Aardvark, Anonymous, Author, Editor, Signed in",
            "no sort: the stored order"
        );
        assert_eq!(
            names(&s, &admin, "/roles?sort=kind,name").await,
            "Anonymous, Signed in, Aardvark, Administrator, Author, Editor",
            "the admin's order: built-in roles first, then by name"
        );
    })
    .await;
}

/// The body of `GET uri` as the administrator, asked for in Arabic.
async fn in_arabic(s: &Services, admin: &str, uri: &str) -> Value {
    let arabic = [("accept-language", "ar-EG,ar;q=0.9,en;q=0.5")];
    let r = send_with(s, "GET", uri, Some(admin), Value::Null, &arabic).await;
    assert_eq!(r.status, 200, "{uri}: {}", r.body);
    r.body
}

/// Issue #239: the server's own words follow `Accept-Language`, through the real router and PostgreSQL. Closest test:
/// `roles_keep_the_stored_order_unless_a_sort_is_asked_for` above, which reads the same list with no language; it is kept as
/// it is (it pins the English names), so this one sends the header and also reads the help of system fields.
#[tokio::test]
async fn built_in_words_follow_the_language_of_the_request() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let roles = in_arabic(&s, &admin, "/roles?sort=kind,name").await;
        let list = roles["data"].as_array().cloned().unwrap_or_default();
        let names: Vec<&str> = list.iter().filter_map(|r| r["name"].as_str()).collect();
        assert_eq!(
            names,
            ["مجهول", "مسجل الدخول", "المسؤول", "Author", "Editor"],
            "a role a person made keeps its name"
        );
        assert_eq!(list[0]["description"], "الزوار الذين لم يسجلوا الدخول");
        let id = in_arabic(&s, &admin, "/fields/articles/id").await;
        assert_eq!(
            id["data"]["meta"]["help_text"],
            "المفتاح الأساسي، يُعيَّن تلقائيًا"
        );
        let title = in_arabic(&s, &admin, "/fields/files/title").await;
        assert_eq!(title["data"]["meta"]["help_text"], "ما تعرضه المكتبة");
        let english = send(&s, "GET", "/fields/articles/id", Some(&admin), Value::Null).await;
        assert_eq!(
            english.body["data"]["meta"]["help_text"],
            "Primary key, assigned automatically"
        );
    })
    .await;
}

/// Issue #239: a refused sign-in answers in the language of the request. Split from
/// `built_in_words_follow_the_language_of_the_request` above, which reads as a signed-in administrator; this one has no
/// token, and both together were longer than the 50-line limit.
#[tokio::test]
async fn a_refused_sign_in_answers_in_the_language_of_the_request() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let login = serde_json::json!({"email": "admin@example.com", "password": "wrong"});
        let arabic = [("accept-language", "ar")];
        let refused = send_with(&s, "POST", "/auth/login", None, login, &arabic).await;
        assert_eq!(refused.status, 401);
        assert_eq!(refused.body["title"], "بيانات الدخول غير صالحة");
        assert_eq!(refused.body["code"], "INVALID_CREDENTIALS");
    })
    .await;
}

/// `method path` with `body` as the administrator, in Arabic.
async fn arabic_call(
    s: &Services,
    admin: &str,
    method: &str,
    path: &str,
    body: Value,
) -> common::Answer {
    send_with(
        s,
        method,
        path,
        Some(admin),
        body,
        &[("accept-language", "ar")],
    )
    .await
}

/// The saved help of `/fields/<path>`, read in English.
async fn saved_help(s: &Services, admin: &str, path: &str) -> Value {
    let r = send(
        s,
        "GET",
        &format!("/fields/{path}"),
        Some(admin),
        Value::Null,
    )
    .await;
    r.body["data"]["meta"]["help_text"].clone()
}

/// Review of #239: translated help the admin sends back for a field Headla made is saved as its English source; the same words
/// on a person's own field are theirs; a rename answers in the reader's language. Closest test:
/// `built_in_words_follow_the_language_of_the_request` above. It is not extended: it reads only, and this one changes fields,
/// which would spoil the reads of that test.
#[tokio::test]
async fn translated_field_help_sent_back_stays_english_at_the_source() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let (english, arabic) = (
            "Primary key, assigned automatically",
            "المفتاح الأساسي، يُعيَّن تلقائيًا",
        );
        let help = serde_json::json!({"meta": {"help_text": arabic}});
        for path in ["articles/id", "articles/title"] {
            let saved = arabic_call(
                &s,
                &admin,
                "PATCH",
                &format!("/fields/{path}"),
                help.clone(),
            )
            .await;
            assert_eq!(saved.status, 200, "{path}: {:?}", saved.body);
        }
        assert_eq!(
            saved_help(&s, &admin, "articles/id").await,
            english,
            "Headla's help is saved in English"
        );
        assert_eq!(
            saved_help(&s, &admin, "articles/title").await,
            arabic,
            "a person's own help is saved as sent"
        );
        let typed = serde_json::json!({"meta": {"help_text": english}});
        let typed = arabic_call(&s, &admin, "PATCH", "/fields/articles/title", typed).await;
        assert_eq!(typed.status, 200, "{:?}", typed.body);
        let to = serde_json::json!({"to": "headline"});
        let renamed = arabic_call(&s, &admin, "POST", "/fields/articles/title/rename", to).await;
        assert_eq!(renamed.status, 200, "{:?}", renamed.body);
        assert_eq!(
            renamed.body["data"]["made"]["meta"]["help_text"], english,
            "help a person typed stays as typed, whatever it equals (issue #1240)"
        );
    })
    .await;
}

/// The help of `/fields/<path>` as a reader in Arabic sees it.
async fn shown_help(s: &Services, admin: &str, path: &str) -> Value {
    let read = in_arabic(s, admin, &format!("/fields/{path}")).await;
    read["data"]["meta"]["help_text"].clone()
}

/// Issue #1240: help is translated by the field it was written for, never because its text equals a built-in message. Closest
/// test: `translated_field_help_sent_back_stays_english_at_the_source` above. It cannot be extended: with these cases it is
/// longer than the 50-line limit.
#[tokio::test]
async fn help_a_person_typed_is_never_put_into_other_words() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let english = "Primary key, assigned automatically";
        let arabic = "المفتاح الأساسي، يُعيَّن تلقائيًا";
        assert_eq!(shown_help(&s, &admin, "articles/id").await, arabic);
        // The field `title` is a person's: the English text of a built-in message, then its translation over it, then the text
        // of a message of `files`; the key `id` is Headla's, with help a person wrote over it, one of them another message.
        for (path, typed) in [
            ("articles/title", english),
            ("articles/title", arabic),
            ("articles/title", "Bytes"),
            ("articles/id", "The number of the article"),
            ("articles/id", "Bytes"),
        ] {
            let help = serde_json::json!({"meta": {"help_text": typed}});
            let uri = format!("/fields/{path}");
            let saved = arabic_call(&s, &admin, "PATCH", &uri, help).await;
            assert_eq!(saved.status, 200, "{path}: {:?}", saved.body);
            assert_eq!(saved.body["data"]["meta"]["help_text"], typed, "{path}");
            assert_eq!(saved_help(&s, &admin, path).await, typed, "{path}");
            assert_eq!(shown_help(&s, &admin, path).await, typed, "{path}");
        }
    })
    .await;
}

/// Issue #1313: a field Headla makes that is made again with its translated help keeps following the reader's language; a field
/// of that name in a collection that is no junction is a person's. Closest test: `help_a_person_typed_is_never_put_into_other_words`
/// above; with these cases it is longer than the 50-line limit.
#[tokio::test]
async fn translated_help_of_a_field_that_is_made_again_is_saved_in_english() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let relation = serde_json::json!({"kind": "m2m", "collection": "articles", "related": "authors", "junction": "writers"});
        let made = arabic_call(&s, &admin, "POST", "/relations", relation).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let order = "writers/link_order";
        let english = saved_help(&s, &admin, order).await;
        let shown = shown_help(&s, &admin, order).await;
        assert_ne!(shown, english);
        let gone = arabic_call(&s, &admin, "DELETE", &format!("/fields/{order}"), Value::Null).await;
        assert!(gone.status < 300, "{:?}", gone.body);
        let field = serde_json::json!({"field": "link_order", "type": "uuid", "meta": {"help_text": shown}});
        for (collection, saved) in [
            ("writers", &english),
            ("articles", &shown),
        ] {
            let uri = format!("/fields/{collection}");
            let again = arabic_call(&s, &admin, "POST", &uri, field.clone()).await;
            assert_eq!(again.status, 200, "{collection}: {:?}", again.body);
            let path = format!("{collection}/link_order");
            assert_eq!(&saved_help(&s, &admin, &path).await, saved, "{path}");
            assert_eq!(shown_help(&s, &admin, &path).await, shown, "{path}");
        }
    })
    .await;
}

/// Review of #239: the built-in role's translated words the admin sends back are saved as English, and a name of the person's
/// own is kept. Split from `translated_field_help_sent_back_stays_english_at_the_source` above: both together were longer
/// than the 50-line limit, and this one changes a role, not a field.
#[tokio::test]
async fn translated_role_words_sent_back_stay_english_at_the_source() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let words =
            serde_json::json!({"name": "مجهول", "description": "الزوار الذين لم يسجلوا الدخول"});
        let role = arabic_call(&s, &admin, "PATCH", "/roles/anon", words).await;
        assert_eq!(role.status, 200, "{:?}", role.body);
        assert_eq!(role.body["data"]["name"], "مجهول");
        let anon = send(&s, "GET", "/roles/anon", Some(&admin), Value::Null).await;
        assert_eq!(anon.body["data"]["name"], "Anonymous");
        assert_eq!(
            anon.body["data"]["description"],
            "Visitors who are not signed in"
        );
        let own = serde_json::json!({"name": "Visitors"});
        let own = arabic_call(&s, &admin, "PATCH", "/roles/anon", own).await;
        assert_eq!(own.status, 200, "{:?}", own.body);
        let anon = send(&s, "GET", "/roles/anon", Some(&admin), Value::Null).await;
        assert_eq!(
            anon.body["data"]["name"], "Visitors",
            "a name of the person's own is saved as sent"
        );
    })
    .await;
}
