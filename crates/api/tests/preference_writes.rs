//! `PATCH /users/me/preferences` writes and logs only the preferences the request sends (issue #1031): a body without the theme
//! neither writes the theme back nor adds a theme entry to the activity list, also when it is sent beside a theme change. The choice
//! and the colours are two preferences of their own: neither writes the other back (issue #1111).
//!
//! The closest tests are `crates/server/tests/theme_preferences.rs` (what a theme change saves) and
//! `a_time_zone_is_saved_by_its_one_name_and_a_bad_one_is_a_400_that_saves_nothing` (`crates/server/tests/admin_language.rs`, two
//! changes at once). They cannot be extended: the merge gate's mutation run (#521) runs only the tests of the crate it changes, so
//! a test in `headla-server` never sees a mutant of the handler in `headla-api`.

mod common;

use headla_core::users::theme::{Base, CustomTheme};
use headla_testkit::wait::beside;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};

const PATH: &str = "/users/me/preferences";

/// Bodies that name no theme: the text size and the font (issue #269), the language and the time zone.
fn without_theme() -> [Value; 5] {
    [
        json!({"text_size": "larger"}),
        json!({"font": "atkinson"}),
        json!({"language": "ar"}),
        json!({"time_zone": "Asia/Yangon"}),
        json!({}),
    ]
}

/// The preferences after the change `body`, as the answer shows them.
async fn patch(app: &axum::Router, token: &str, body: &Value) -> Value {
    let (st, v) = common::send(app, "PATCH", PATH, Some(token), &body.to_string()).await;
    assert_eq!(st, 200, "{body}: {v}");
    v["data"].clone()
}

/// The preferences as they are stored.
async fn stored(app: &axum::Router, token: &str) -> Value {
    let (st, v) = common::send(app, "GET", PATH, Some(token), "").await;
    assert_eq!(st, 200, "{v}");
    v["data"].clone()
}

/// What the activity list holds of each change of a person, oldest first.
async fn logged(app: &axum::Router, token: &str) -> Vec<Value> {
    let path = "/activity?collection=users&action=update&sort=id&limit=100";
    let (st, v) = common::send(app, "GET", path, Some(token), "").await;
    assert_eq!(st, 200, "{v}");
    let entries = v["data"].as_array().cloned().unwrap_or_default();
    entries.iter().map(|e| e["after"].clone()).collect()
}

fn colours(base: Base) -> Value {
    CustomTheme::from_base(base).export()
}

#[tokio::test]
async fn a_body_writes_and_logs_only_what_it_names() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let mut log = logged(&app, &admin).await;
        // The colours alone are saved with the choice the person has, and logged without it.
        let themes = [
            json!({"theme": "dark"}),
            json!({"custom_theme": colours(Base::Dark)}),
            json!({"theme": "light", "custom_theme": colours(Base::Light)}),
        ];
        let mut want = stored(&app, &admin).await;
        for body in themes.into_iter().chain(without_theme()) {
            let named = body.as_object().cloned().unwrap_or_default();
            for (name, value) in &named {
                want[name] = value.clone();
            }
            assert_eq!(patch(&app, &admin, &body).await, want, "{body}: the answer");
            assert_eq!(stored(&app, &admin).await, want, "{body}: what is stored");
            if !named.is_empty() {
                log.push(body);
            }
            assert_eq!(logged(&app, &admin).await, log);
        }
        // Who asks is checked before what they send.
        let bad = r#"{"language": "ar_EG"}"#;
        let (st, v) = common::send(&app, "PATCH", PATH, None, bad).await;
        assert_eq!(st, 403, "{v}");
    })
    .await;
}

// Beside the test above, which sends one request at a time: a theme read before another request saved a new one was written back.
#[tokio::test]
async fn a_change_sent_beside_a_theme_change_never_writes_the_old_theme_back() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let dark = json!({"theme": "dark"});
        for round in 0..4 {
            for body in without_theme() {
                patch(&app, &admin, &json!({"theme": "light"})).await;
                tokio::join!(patch(&app, &admin, &dark), patch(&app, &admin, &body));
                let now = stored(&app, &admin).await;
                assert_eq!(now["theme"], "dark", "round {round}, beside {body}");
            }
            // The colours and the choice, each sent alone at the same moment, are both saved.
            patch(
                &app,
                &admin,
                &json!({"theme": "light", "custom_theme": null}),
            )
            .await;
            let body = json!({"custom_theme": colours(Base::Dark)});
            tokio::join!(patch(&app, &admin, &dark), patch(&app, &admin, &body));
            let now = stored(&app, &admin).await;
            assert_eq!(now["theme"], "dark", "round {round}, beside the colours");
            assert_eq!(now["custom_theme"], body["custom_theme"], "round {round}");
        }
    })
    .await;
}

// Beside the test above, whose requests overlap only by chance: here the other change commits after the request has read and before it
// writes, each time.
#[tokio::test]
async fn a_change_saved_in_the_middle_of_a_request_is_kept_and_answered() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let start = json!({"theme": "light", "custom_theme": colours(Base::Light)});
        let new_colours = json!({"custom_theme": colours(Base::Dark)});
        let cases = [
            (
                "UPDATE headla_user_preferences SET theme = 'dark'",
                new_colours.clone(),
                json!({"theme": "dark", "custom_theme": new_colours["custom_theme"]}),
            ),
            (
                "UPDATE headla_user_preferences SET custom_theme = NULL",
                json!({"theme": "dark"}),
                json!({"theme": "dark", "custom_theme": null}),
            ),
            (
                "UPDATE headla_user_preferences SET language = 'ar', time_zone = 'Asia/Yangon'",
                json!({"text_size": "large"}),
                json!({"language": "ar", "time_zone": "Asia/Yangon", "text_size": "large"}),
            ),
        ];
        for (other, body, want) in cases {
            patch(&app, &admin, &start).await;
            let answer = beside(&env.db.pool, other, patch(&app, &admin, &body)).await;
            assert_eq!(answer, stored(&app, &admin).await, "{other}: the answer");
            for (name, value) in want.as_object().into_iter().flatten() {
                assert_eq!(&answer[name], value, "{name} after {other}");
            }
        }
        // Colours removed in the middle: the choice "custom" would have none, so it is refused and nothing is saved.
        patch(&app, &admin, &start).await;
        let custom = json!({"theme": "custom"}).to_string();
        let request = common::send(&app, "PATCH", PATH, Some(&admin), &custom);
        let removed = "UPDATE headla_user_preferences SET custom_theme = NULL";
        let (status, v) = beside(&env.db.pool, removed, request).await;
        assert_eq!(
            (status, &v["errors"][0]["field"]),
            (400, &json!("custom_theme")),
            "{v}"
        );
        assert_eq!(stored(&app, &admin).await["theme"], "light");
    })
    .await;
}
