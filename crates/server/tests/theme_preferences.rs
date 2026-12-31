//! The theme of each person through the API (issue #124): the default follows the system, a choice and a custom theme are saved for
//! the signed-in person only and follow them to another sign-in, and what is not a known choice, a `#rrggbb` colour of the fixed
//! names, or a theme above the contrast minimum is refused and changes nothing.

mod common;

use common::{access_token, send, Services};
use headla_core::users::theme::{Base, CustomTheme};
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn prefs(s: &Services, token: &str) -> Value {
    let a = send(s, "GET", "/users/me/preferences", Some(token), Value::Null).await;
    assert_eq!(a.status, 200, "{:?}", a.body);
    a.body["data"].clone()
}

/// The services and a token of the admin account.
async fn admin_in(services: headla_services::Services) -> (Services, String) {
    let s: Services = Arc::new(services);
    let token = access_token(&s, "admin@example.com", ADMIN_PW).await;
    (s, token)
}

async fn patch(s: &Services, token: &str, body: Value) -> (u16, Value) {
    let a = send(s, "PATCH", "/users/me/preferences", Some(token), body).await;
    (a.status, a.body)
}

#[tokio::test]
async fn the_default_follows_the_system_and_a_choice_follows_the_person_to_another_sign_in() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        assert_eq!(
            prefs(&s, &admin).await,
            json!({"theme": "system", "custom_theme": null, "text_size": "default", "font": "default"})
        );
        let me = send(&s, "GET", "/users/me", Some(&admin), Value::Null).await;
        assert_eq!(me.body["data"]["preferences"]["theme"], "system");
        let (status, body) = patch(&s, &admin, json!({"theme": "dark"})).await;
        assert_eq!(
            (status, &body["data"]["theme"]),
            (200, &json!("dark")),
            "{body}"
        );
        // Another sign-in (another browser) reads the same choice; another person does not.
        let again = access_token(&s, "admin@example.com", ADMIN_PW).await;
        assert_eq!(prefs(&s, &again).await["theme"], "dark");
        let me = send(&s, "GET", "/users/me", Some(&again), Value::Null).await;
        assert_eq!(me.body["data"]["preferences"]["theme"], "dark");
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        assert_eq!(prefs(&s, &author).await["theme"], "system");
        let (_, light) = patch(&s, &author, json!({"theme": "light"})).await;
        assert_eq!(light["data"]["theme"], "light");
        assert_eq!(
            prefs(&s, &admin).await["theme"],
            "dark",
            "a choice is the person's own"
        );
    })
    .await;
}

// Closest test: the one above (the theme follows the person); it cannot be extended without growing past the 50-line limit.
#[tokio::test]
async fn the_text_size_and_font_are_kept_while_the_theme_changes_follow_the_person_and_two_quick_requests_both_stay(
) {
    with_env(true, |env| async move {
        let (s, admin) = admin_in(env.offline_services()).await;
        patch(&s, &admin, json!({"theme": "dark", "text_size": "default"})).await;
        // Issue #269: the size of the text and the font are saved by themselves, kept while the theme changes, and follow the person.
        let (status, body) = patch(&s, &admin, json!({"text_size": "larger", "font": "atkinson"})).await;
        assert_eq!((status, &body["data"]["text_size"], &body["data"]["theme"]), (200, &json!("larger"), &json!("dark")), "{body}");
        let (_, only_theme) = patch(&s, &admin, json!({"theme": "light"})).await;
        assert_eq!((&only_theme["data"]["text_size"], &only_theme["data"]["font"]), (&json!("larger"), &json!("atkinson")));
        let again = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let me = send(&s, "GET", "/users/me", Some(&again), Value::Null).await;
        assert_eq!(me.body["data"]["preferences"]["text_size"], "larger");
        assert_eq!(me.body["data"]["preferences"]["font"], "atkinson");
        patch(&s, &admin, json!({"theme": "dark", "text_size": "default", "font": "default"})).await;
        // A size-only and a font-only request sent together (two quick clicks) both stay: each writes only the column it names.
        for round in 0..8 {
            let (size, font) = if round % 2 == 0 { ("larger", "atkinson") } else { ("small", "default") };
            patch(&s, &admin, json!({"text_size": "default", "font": if round % 2 == 0 { "default" } else { "atkinson" }})).await;
            let (a, b) = tokio::join!(
                patch(&s, &admin, json!({"text_size": size})),
                patch(&s, &admin, json!({"font": font}))
            );
            assert_eq!((a.0, b.0), (200, 200));
            let now = prefs(&s, &admin).await;
            assert_eq!((&now["text_size"], &now["font"]), (&json!(size), &json!(font)), "round {round}");
        }
        patch(&s, &admin, json!({"text_size": "default", "font": "default"})).await;
        // A request that changes nothing still answers with what is stored (it writes the column it names; it never skips on a stale read).
        let (_, same) = patch(&s, &admin, json!({"text_size": "default"})).await;
        assert_eq!((&same["data"]["text_size"], &same["data"]["theme"]), (&json!("default"), &json!("dark")));
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        assert_eq!(prefs(&s, &author).await["text_size"], "default");
    })
    .await;
}

// Closest test: the size/font race test above; it is already at the 50-line limit, so the theme-and-size race is its own test.
#[tokio::test]
async fn a_size_click_sent_beside_a_theme_click_never_writes_the_old_theme_back() {
    with_env(true, |env| async move {
        let (s, admin) = admin_in(env.offline_services()).await;
        for round in 0..8 {
            let (theme, size) = if round % 2 == 0 { ("dark", "larger") } else { ("light", "small") };
            patch(&s, &admin, json!({"theme": if round % 2 == 0 { "light" } else { "dark" }, "text_size": "default"})).await;
            let (a, b) = tokio::join!(
                patch(&s, &admin, json!({"theme": theme})),
                patch(&s, &admin, json!({"text_size": size}))
            );
            assert_eq!((a.0, b.0), (200, 200));
            let now = prefs(&s, &admin).await;
            assert_eq!((&now["theme"], &now["text_size"]), (&json!(theme), &json!(size)), "round {round}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_custom_theme_is_saved_kept_while_another_choice_is_made_and_removed_with_null() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let mut theme = CustomTheme::from_base(Base::Dark).export();
        theme["colours"]["accent"] = json!("#FFD166");
        let (status, body) = patch(
            &s,
            &admin,
            json!({"theme": "custom", "custom_theme": theme}),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["data"]["custom_theme"]["colours"]["accent"], "#ffd166");
        let (_, kept) = patch(&s, &admin, json!({"theme": "light"})).await;
        assert_eq!(
            kept["data"]["custom_theme"]["base"], "dark",
            "the theme is kept while another is chosen"
        );
        let (_, gone) = patch(&s, &admin, json!({"theme": "system", "custom_theme": null})).await;
        assert_eq!(gone["data"]["custom_theme"], Value::Null);
        let (status, _) = patch(&s, &admin, json!({"theme": "custom"})).await;
        assert_eq!(status, 400, "custom needs colours");
    })
    .await;
}

fn hostile() -> Vec<Value> {
    let base = CustomTheme::from_base(Base::Light).export();
    let with = |name: &str, value: Value| {
        let mut t = base.clone();
        t["colours"][name] = value;
        t
    };
    let mut weak = base.clone();
    weak["colours"]["text"] = json!("#e6e6e6");
    let mut stranger = base.clone();
    stranger["colours"]["--page"] = json!("#000000");
    let mut css = base.clone();
    css["css"] = json!("body{display:none}");
    vec![
        with("accent", json!("#fff;} body{display:none}")),
        with("accent", json!("url(https://example.org/x)")),
        with("surface", json!("</style><script>alert(1)</script>")),
        with("border", json!("red")),
        with("danger", json!(12)),
        weak,
        stranger,
        css,
        json!("not an object"),
    ]
}

#[tokio::test]
async fn a_theme_that_is_not_hex_colours_of_the_fixed_names_or_fails_contrast_is_refused_and_changes_nothing(
) {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        patch(&s, &admin, json!({"theme": "dark"})).await;
        for custom in hostile() {
            let (status, body) = patch(
                &s,
                &admin,
                json!({"theme": "custom", "custom_theme": custom}),
            )
            .await;
            assert_eq!(status, 400, "{custom}: {body}");
            assert!(body["code"].is_string(), "{body}");
        }
        for choice in [json!("sepia"), json!(7), json!(null), json!("DARK")] {
            let (status, _) = patch(&s, &admin, json!({ "theme": choice })).await;
            assert_eq!(status, 400, "{choice}");
        }
        // Issue #269: a size or a font that is not listed is refused, and a good theme sent with it is not saved either.
        for (size, font) in [("huge", "default"), ("default", "comic"), ("Larger", "default"), ("100%;}", "default")] {
            let (status, body) = patch(&s, &admin, json!({"theme": "light", "text_size": size, "font": font})).await;
            assert_eq!(status, 400, "{size} {font}: {body}");
        }
        let (status, _) = patch(&s, &admin, json!({"text_size": 3})).await;
        assert_eq!(status, 400);
        let still = prefs(&s, &admin).await;
        assert_eq!(
            still,
            json!({"theme": "dark", "custom_theme": null, "text_size": "default", "font": "default"}),
            "nothing was saved"
        );
    })
    .await;
}

#[tokio::test]
async fn nobody_reads_or_saves_a_theme_without_signing_in() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        for method in ["GET", "PATCH"] {
            let a = send(
                &s,
                method,
                "/users/me/preferences",
                None,
                json!({"theme": "dark"}),
            )
            .await;
            assert!(a.status == 401 || a.status == 403, "{method}: {}", a.status);
        }
    })
    .await;
}
