//! The theme preferences of the signed-in person: saved for them only, checked before they are stored.

use super::*;
use crate::testing::{actions, role, services, user};
use headla_core::users::theme::{Base, Choice, CustomTheme};
use serde_json::json;

pub(super) fn snap() -> Snapshot {
    Snapshot {
        roles: vec![role(ANON_ROLE, false), role("editor", false)],
        user_roles: vec![UserRole {
            user_id: "e".into(),
            role_id: "editor".into(),
        }],
        ..Default::default()
    }
}

pub(super) fn caller(id: &str) -> Caller {
    Caller {
        user: Some(id.into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    }
}

#[tokio::test]
async fn a_person_who_never_chose_follows_the_system() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let p = s.users.preferences(&caller("e")).await;
    assert_eq!(p.map(|p| p.choice), Ok(Choice::System));
}

#[tokio::test]
async fn the_choice_is_saved_for_the_signed_in_person_and_logged() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let saved = s
        .users
        .set_preferences(&caller("e"), &json!({"theme": "dark"}))
        .await;
    assert!(saved.is_ok(), "{saved:?}");
    assert_eq!(
        s.users.preferences(&caller("e")).await.map(|p| p.choice),
        Ok(Choice::Dark)
    );
    assert_eq!(actions(&f.log), vec!["update users e"]);
}

#[tokio::test]
async fn a_custom_theme_is_kept_with_the_choice_and_a_bad_one_is_refused() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let theme = CustomTheme::from_base(Base::Dark).export();
    let ok = s
        .users
        .set_preferences(
            &caller("e"),
            &json!({"theme": "custom", "custom_theme": theme}),
        )
        .await;
    assert!(ok.is_ok(), "{ok:?}");
    let mut weak = theme.clone();
    weak["colours"]["text"] = json!("#10141f");
    for (choice, custom) in [
        (json!("custom"), weak),
        (json!("sepia"), theme.clone()),
        (json!("custom"), json!(null)),
    ] {
        let refused = s
            .users
            .set_preferences(
                &caller("e"),
                &json!({"theme": choice, "custom_theme": custom}),
            )
            .await;
        assert!(refused.is_err(), "{choice} {custom}");
    }
    let kept = s.users.preferences(&caller("e")).await.ok();
    assert_eq!(
        kept.map(|p| p.choice),
        Some(Choice::Custom),
        "a refused change leaves the saved one"
    );
    assert_eq!(f.log.lock().map(|l| l.len()).ok(), Some(1));
}

#[tokio::test]
async fn leaving_the_custom_theme_out_keeps_it_and_null_removes_it() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let theme = CustomTheme::from_base(Base::Light).export();
    let who = caller("e");
    assert!(s
        .users
        .set_preferences(&who, &json!({"theme": "custom", "custom_theme": theme}))
        .await
        .is_ok());
    assert!(s
        .users
        .set_preferences(&who, &json!({"theme": "dark"}))
        .await
        .is_ok());
    let kept = s.users.preferences(&who).await.ok();
    assert_eq!(
        kept.map(|p| (p.choice, p.custom_json())),
        Some((Choice::Dark, theme))
    );
    let gone = s
        .users
        .set_preferences(&who, &json!({"theme": "light", "custom_theme": null}))
        .await;
    assert_eq!(gone, Ok(()));
    let left = s.users.preferences(&who).await;
    assert_eq!(left.map(|p| p.custom_json()), Ok(json!(null)));
    assert!(
        s.users
            .set_preferences(&who, &json!({"theme": "custom"}))
            .await
            .is_err(),
        "custom needs colours"
    );
}

#[tokio::test]
async fn nobody_saves_a_theme_without_signing_in() {
    let (s, _) = services(snap());
    let refused = s
        .users
        .set_preferences(&Caller::anon(), &json!({"theme": "dark"}))
        .await;
    assert!(refused.is_err());
    assert!(s.users.preferences(&Caller::anon()).await.is_err());
}

#[tokio::test]
async fn a_person_saves_their_language_and_none_follows_the_browser() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    assert_eq!(s.users.language(&me).await.unwrap(), None);
    assert_eq!(
        s.users.set_language(&me, &json!("ar")).await.unwrap(),
        Some("ar".to_string())
    );
    assert_eq!(s.users.language(&me).await.unwrap(), Some("ar".to_string()));
    assert_eq!(
        s.users.me(&me).await.unwrap().language,
        Some("ar".to_string())
    );
    // Issue #292: a search reads a typed day in the order of the language the person chose, unless the request names a locale.
    assert_eq!(
        s.users.search_locale(&me, None).await,
        Some("ar".to_string())
    );
    assert_eq!(
        s.users.search_locale(&me, Some("en-US".into())).await,
        Some("en-US".to_string())
    );
    assert_eq!(s.users.search_locale(&Caller::anon(), None).await, None);
    assert_eq!(s.users.set_language(&me, &json!(null)).await.unwrap(), None);
    assert_eq!(s.users.language(&me).await.unwrap(), None);
    assert_eq!(s.users.search_locale(&me, None).await, None);
    assert_eq!(actions(&f.log), vec!["update users e", "update users e"]);
}

#[tokio::test]
async fn a_language_that_is_not_a_tag_is_refused_and_nothing_is_stored_or_logged() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    for bad in [json!("<script>"), json!(5), json!("ar_EG")] {
        assert!(s.users.set_language(&me, &bad).await.is_err(), "{bad}");
    }
    assert_eq!(s.users.language(&me).await.unwrap(), None);
    assert!(actions(&f.log).is_empty());
    assert!(s
        .users
        .set_language(&Caller::anon(), &json!("ar"))
        .await
        .is_err());
    assert!(s.users.language(&Caller::anon()).await.is_err());
}

#[tokio::test]
async fn saving_the_language_keeps_the_theme_and_saving_the_theme_keeps_the_language() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    s.users
        .set_preferences(&me, &json!({"theme": "dark"}))
        .await
        .unwrap();
    s.users.set_language(&me, &json!("ar")).await.unwrap();
    assert_eq!(s.users.preferences(&me).await.unwrap().choice, Choice::Dark);
    s.users
        .set_preferences(&me, &json!({"theme": "light"}))
        .await
        .unwrap();
    assert_eq!(s.users.language(&me).await.unwrap(), Some("ar".to_string()));
}

// New: the closest, `a_person_saves_their_language_and_none_follows_the_browser`, is about the language alone; this one shows the
// zone is saved by its one name, keeps the language, and a bad zone stores nothing (issue #109).
#[tokio::test]
async fn a_person_saves_a_time_zone_by_its_one_name_and_a_bad_one_stores_nothing() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    s.users.set_language(&me, &json!("ar")).await.unwrap();
    let saved = s
        .users
        .set_personal(&me, &json!({"time_zone": "Asia/Rangoon"}))
        .await
        .unwrap();
    assert_eq!(saved.time_zone.as_deref(), Some("Asia/Yangon"));
    assert_eq!(saved.language.as_deref(), Some("ar"), "the language stays");
    let me_now = s.users.me(&me).await.unwrap();
    assert_eq!(me_now.time_zone.as_deref(), Some("Asia/Yangon"));
    for bad in [json!("Mars/Base"), json!(3), json!({"zone": "UTC"})] {
        let body = json!({"language": "de", "time_zone": bad});
        assert!(s.users.set_personal(&me, &body).await.is_err(), "{bad}");
    }
    let kept = s.users.personal(&me).await.unwrap();
    assert_eq!(
        (kept.language.as_deref(), kept.time_zone.as_deref()),
        (Some("ar"), Some("Asia/Yangon"))
    );
    assert_eq!(actions(&f.log), vec!["update users e", "update users e"]);
    let cleared = s
        .users
        .set_personal(&me, &json!({"time_zone": null}))
        .await
        .unwrap();
    assert_eq!(cleared.time_zone, None);
    assert!(s
        .users
        .set_personal(&Caller::anon(), &json!({"time_zone": "UTC"}))
        .await
        .is_err());
}
