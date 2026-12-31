//! Tests of the sign-in method registry.

use super::*;

#[test]
fn password_starts_with_credentials_and_the_providers_send_the_person_away() {
    assert_eq!(
        shared().ids().collect::<Vec<_>>(),
        ["password", "google", "microsoft", "github", "oidc"]
    );
    for id in ["google", "microsoft", "github", "oidc"] {
        let m = shared().get(id);
        assert!(
            m.is_some_and(|m| m.flow() == Flow::Redirect && m.preset().is_some()),
            "{id}"
        );
    }
    assert!(shared().duplicate_ids().is_empty());
    let m = shared().get("password");
    assert!(m.is_some_and(|m| m.flow() == Flow::Credentials && !m.covers_second_factor()));
    assert_eq!(Flow::Credentials.word(), "credentials");
}

#[test]
fn every_method_has_a_label_and_the_words_of_a_flow() {
    for m in shared().all() {
        assert!(
            !m.meta().label.is_empty() && !m.meta().icon.is_empty(),
            "{}",
            m.id()
        );
        assert!(!m.flow().word().is_empty());
    }
}
