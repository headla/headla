//! The language of the admin through the API (issue #21): each person saves their own with `PATCH /users/me/preferences`, it comes back
//! in `GET /users/me` and `GET /users/me/preferences`, none follows the browser, a value that is not a language tag is a 400 that names
//! `language` and saves nothing (not even the theme sent with it), and nobody sets another person's language or one without signing in.

mod common;

use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn language_of(s: &Services, token: &str) -> Value {
    let me = send(s, "GET", "/users/me", Some(token), Value::Null).await;
    me.body["data"]["preferences"]["language"].clone()
}

#[tokio::test]
async fn a_language_is_saved_read_back_and_removed() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(
            language_of(&s, &editor).await,
            Value::Null,
            "follows the browser at first"
        );
        let set = send(
            &s,
            "PATCH",
            "/users/me/preferences",
            Some(&editor),
            json!({"language": "ar"}),
        )
        .await;
        assert_eq!(set.status, 200, "{:?}", set.body);
        assert_eq!(set.body["data"]["language"], "ar");
        assert_eq!(set.body["data"]["theme"], "system", "the theme stays");
        assert_eq!(language_of(&s, &editor).await, "ar");
        let read = send(
            &s,
            "GET",
            "/users/me/preferences",
            Some(&editor),
            Value::Null,
        )
        .await;
        assert_eq!(read.body["data"]["language"], "ar");
        let dark = send(
            &s,
            "PATCH",
            "/users/me/preferences",
            Some(&editor),
            json!({"theme": "dark"}),
        )
        .await;
        assert_eq!(
            dark.body["data"]["language"], "ar",
            "a theme change keeps the language"
        );
        let none = send(
            &s,
            "PATCH",
            "/users/me/preferences",
            Some(&editor),
            json!({"language": null}),
        )
        .await;
        assert_eq!(none.body["data"]["language"], Value::Null);
        assert_eq!(none.body["data"]["theme"], "dark");
    })
    .await;
}

#[tokio::test]
async fn a_language_that_is_not_a_tag_is_a_400_and_saves_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        for bad in [
            json!("<script>"),
            json!("ar_EG"),
            json!(7),
            json!("x".repeat(80)),
        ] {
            let body = json!({"theme": "dark", "language": bad});
            let a = send(&s, "PATCH", "/users/me/preferences", Some(&editor), body).await;
            assert_eq!(a.status, 400, "{bad}: {:?}", a.body);
            assert_eq!(a.body["errors"][0]["field"], "language", "{:?}", a.body);
        }
        let read = send(
            &s,
            "GET",
            "/users/me/preferences",
            Some(&editor),
            Value::Null,
        )
        .await;
        assert_eq!(
            read.body["data"]["theme"], "system",
            "the theme sent with a bad language was not saved"
        );
        assert_eq!(read.body["data"]["language"], Value::Null);
    })
    .await;
}

#[tokio::test]
async fn each_person_has_their_own_language_and_nobody_sets_one_without_signing_in() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        send(
            &s,
            "PATCH",
            "/users/me/preferences",
            Some(&editor),
            json!({"language": "ar"}),
        )
        .await;
        assert_eq!(language_of(&s, &editor).await, "ar");
        assert_eq!(
            language_of(&s, &admin).await,
            Value::Null,
            "another person's language is not theirs"
        );
        let anon = send(
            &s,
            "PATCH",
            "/users/me/preferences",
            None,
            json!({"language": "ar"}),
        )
        .await;
        assert_eq!(anon.status, 403, "{:?}", anon.body);
    })
    .await;
}

/// Whoever may read the person sees their zone on their profile (review of issue #109), in the list and on its own.
async fn profile_shows_zone(s: &Services, me: &Value) {
    let admin = access_token(s, "admin@example.com", ADMIN_PW).await;
    let id = me["data"]["id"].as_str().unwrap_or_default().to_string();
    let one = send(s, "GET", &format!("/users/{id}"), Some(&admin), Value::Null).await;
    assert_eq!(
        one.body["data"]["time_zone"], "Asia/Yangon",
        "{:?}",
        one.body
    );
    let all = send(s, "GET", "/users", Some(&admin), Value::Null).await;
    let listed = all.body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|u| u["id"] == id.as_str());
    assert_eq!(
        listed.map(|u| u["time_zone"].clone()),
        Some(json!("Asia/Yangon"))
    );
}

/// A zone that is not one, not text or too long is a 400 naming `time_zone`, and the theme sent with it is not saved either: an
/// empty change afterwards still answers the dark theme and the zone kept before.
async fn bad_zones_save_nothing(s: &Services, editor: &str) {
    let patch = |body: Value| send(s, "PATCH", "/users/me/preferences", Some(editor), body);
    for bad in [json!("Mars/Base"), json!(9), json!("x".repeat(80))] {
        let refused = patch(json!({"theme": "light", "time_zone": bad})).await;
        assert_eq!(refused.status, 400, "{bad}: {:?}", refused.body);
        assert_eq!(
            refused.body["errors"][0]["field"], "time_zone",
            "{:?}",
            refused.body
        );
    }
    let read = patch(json!({})).await;
    assert_eq!(
        (
            read.body["data"]["theme"].clone(),
            read.body["data"]["time_zone"].clone()
        ),
        (json!("dark"), json!("Asia/Yangon"))
    );
}

/// Clearing the zone removes only the zone: the language chosen with it stays.
async fn a_cleared_zone_keeps_the_rest(s: &Services, editor: &str) {
    let cleared = send(
        s,
        "PATCH",
        "/users/me/preferences",
        Some(editor),
        json!({"time_zone": null}),
    )
    .await;
    assert!(
        cleared.body["data"].get("time_zone").is_none(),
        "{:?}",
        cleared.body
    );
    assert_eq!(
        cleared.body["data"]["language"], "ar",
        "clearing the zone keeps the language"
    );
}

/// The account page saves the language and the zone from two cards: two changes at once each keep only what they name, so neither
/// loses the other (review 2 of issue #109).
async fn two_changes_at_once_keep_both(s: &Services, editor: &str) {
    let patch = |body: Value| send(s, "PATCH", "/users/me/preferences", Some(editor), body);
    for (lang, zone) in [
        ("ar", "Europe/Berlin"),
        ("de", "Asia/Tokyo"),
        ("en", "UTC"),
        ("ar", "Asia/Yangon"),
    ] {
        let (a, b) = tokio::join!(
            patch(json!({"language": lang})),
            patch(json!({"time_zone": zone}))
        );
        assert_eq!(
            (a.status, b.status),
            (200, 200),
            "{:?} {:?}",
            a.body,
            b.body
        );
        let me = send(s, "GET", "/users/me", Some(editor), Value::Null).await;
        let kept = &me.body["data"]["preferences"];
        assert_eq!(
            (kept["language"].clone(), kept["time_zone"].clone()),
            (json!(lang), json!(zone))
        );
    }
}

// New: the closest, `a_language_is_saved_read_back_and_removed`, saves a language; the time zone (issue #109) has its own rules (one
// name for a zone, a 400 on `time_zone`), and joining them would make that test check two things.
#[tokio::test]
async fn a_time_zone_is_saved_by_its_one_name_and_a_bad_one_is_a_400_that_saves_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let patch = |body: Value| send(&s, "PATCH", "/users/me/preferences", Some(&editor), body);
        let set = patch(json!({"time_zone": "Asia/Rangoon", "language": "ar"})).await;
        assert_eq!(set.status, 200, "{:?}", set.body);
        assert_eq!(
            set.body["data"]["time_zone"], "Asia/Yangon",
            "the old name is kept as the zone it links to"
        );
        let me = send(&s, "GET", "/users/me", Some(&editor), Value::Null).await;
        assert_eq!(me.body["data"]["preferences"]["time_zone"], "Asia/Yangon");
        profile_shows_zone(&s, &me.body).await;
        let theme = patch(json!({"theme": "dark"})).await;
        assert_eq!(
            theme.body["data"]["time_zone"], "Asia/Yangon",
            "a theme change keeps the zone"
        );
        bad_zones_save_nothing(&s, &editor).await;
        a_cleared_zone_keeps_the_rest(&s, &editor).await;
        two_changes_at_once_keep_both(&s, &editor).await;
        let anon = send(
            &s,
            "PATCH",
            "/users/me/preferences",
            None,
            json!({"time_zone": "UTC"}),
        )
        .await;
        assert_eq!(anon.status, 403, "{:?}", anon.body);
    })
    .await;
}
