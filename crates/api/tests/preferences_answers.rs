//! `/users/me/preferences` and `/users/me` through the API router of this crate (issues #109 and #269): what a person chose (the theme,
//! the language, the time zone, the size of the text and the font) is saved, and both routes answer it.
//!
//! The closest tests are the preference tests of `headla-server` (`crates/server/tests`), which ask the same routes through the whole
//! app. They cannot be extended: the merge gate's mutation run (#521) runs only the tests of the crate it changes, so a test in
//! `headla-server` never sees a mutant of `preferences_wire` or `change` in `headla-api`.

mod common;

use headla_testkit::{with_env, ADMIN_PW};

#[tokio::test]
async fn both_routes_answer_the_values_that_were_chosen_and_a_theme_alone_is_saved() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let patch = |body: &'static str| {
            let (app, admin) = (app.clone(), admin.clone());
            async move { common::send(&app, "PATCH", "/users/me/preferences", Some(&admin), body).await }
        };
        // A body that names only the theme saves it (it does not need `custom_theme` beside it).
        let (st, v) = patch(r#"{"theme":"dark"}"#).await;
        assert_eq!((st, v["data"]["theme"].as_str()), (200, Some("dark")), "{v}");
        let (_, v) = common::send(&app, "GET", "/users/me/preferences", Some(&admin), "").await;
        assert_eq!(v["data"]["theme"], "dark", "the theme alone was saved: {v}");
        // The language, the time zone, the size of the text and the font are answered as they were chosen, by both routes.
        let body = r#"{"language":"ar","time_zone":"Asia/Yangon","text_size":"large","font":"atkinson"}"#;
        let (st, v) = patch(body).await;
        assert_eq!(st, 200, "{v}");
        let (_, prefs) = common::send(&app, "GET", "/users/me/preferences", Some(&admin), "").await;
        let (_, me) = common::send(&app, "GET", "/users/me", Some(&admin), "").await;
        for answer in [&prefs["data"], &me["data"]["preferences"]] {
            let got = ["theme", "language", "time_zone", "text_size", "font"].map(|k| answer[k].as_str());
            let want = [Some("dark"), Some("ar"), Some("Asia/Yangon"), Some("large"), Some("atkinson")];
            assert_eq!(got, want, "{answer}");
        }
    })
    .await;
}
