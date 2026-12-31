//! The size of the text and the font of the signed-in person (issue #269): saved for them only, checked before they are stored.

use super::tests::{caller, snap};
use super::*;
use crate::testing::{actions, services, user};
use serde_json::json;

#[tokio::test]
async fn a_person_saves_the_size_of_the_text_and_the_font_and_only_a_change_is_logged() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    assert_eq!(s.users.reading(&me).await.unwrap(), Reading::default());
    let big = s
        .users
        .set_reading(&me, Some(&json!("larger")), None)
        .await
        .unwrap();
    assert_eq!(
        (big.text_size.as_str(), big.font.as_str()),
        ("larger", "default")
    );
    let both = s
        .users
        .set_reading(&me, None, Some(&json!("atkinson")))
        .await
        .unwrap();
    assert_eq!(
        (both.text_size.as_str(), both.font.as_str()),
        ("larger", "atkinson")
    );
    // The same choice again is not a change: nothing is logged. Theme and language stay.
    s.users
        .set_reading(&me, Some(&json!("larger")), Some(&json!("atkinson")))
        .await
        .unwrap();
    s.users.set_language(&me, &json!("ar")).await.unwrap();
    s.users
        .set_preferences(&me, &json!({"theme": "dark"}))
        .await
        .unwrap();
    assert_eq!(s.users.reading(&me).await.unwrap(), both);
    assert_eq!(s.users.me(&me).await.unwrap().reading, both);
    assert_eq!(actions(&f.log).len(), 4);
    // A request logs only the words it names: the font request does not log a size it never asked for.
    let after: Vec<Option<serde_json::Value>> = f
        .log
        .lock()
        .unwrap()
        .iter()
        .map(|a| a.after.clone())
        .collect();
    assert_eq!(after[0], Some(json!({ "text_size": "larger" })));
    assert_eq!(after[1], Some(json!({ "font": "atkinson" })));
}

#[tokio::test]
async fn a_size_or_font_that_is_not_listed_is_refused_and_nothing_is_stored_or_logged() {
    let (s, f) = services(snap());
    f.users.add(user("e", "e@example.com"), &["editor"]);
    let me = caller("e");
    assert!(s
        .users
        .set_reading(&me, Some(&json!("huge")), None)
        .await
        .is_err());
    assert!(s
        .users
        .set_reading(&me, Some(&json!("large")), Some(&json!("comic")))
        .await
        .is_err());
    assert_eq!(s.users.reading(&me).await.unwrap(), Reading::default());
    assert!(actions(&f.log).is_empty());
    assert!(s
        .users
        .set_reading(&Caller::anon(), Some(&json!("large")), None)
        .await
        .is_err());
    assert!(s.users.reading(&Caller::anon()).await.is_err());
}
