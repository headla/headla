//! Tests of the key ids of access tokens (issue #76): a token names the key that signed it, is
//! checked with that key, still verifies after a rotation while the key is in the keyring, and stops
//! verifying when it is not.

use super::*;

const NEW: &[u8] = b"integration-test-signing-key-0123456789";
const OLD: &[u8] = b"an older secret that was replaced";
const AUD: &str = "https://cms.example.com";

fn who() -> Subject<'static> {
    Subject {
        user: "u1",
        roles: vec![],
        session: "s1",
        version: 0,
        audience: AUD,
    }
}

fn keys(ring: &Keyring) -> TokenKeys {
    TokenKeys::new(ring)
}

fn kid(token: &str) -> Option<String> {
    jsonwebtoken::decode_header(token).ok().and_then(|h| h.kid)
}

#[test]
fn a_token_names_the_key_that_signed_it() {
    let ring = Keyring::new(NEW, &[OLD]);
    let t = sign_with(&keys(&ring), who(), now()).unwrap_or_default();
    assert_eq!(kid(&t).as_deref(), Some(ring.current().id()));
    assert!(verify_with(&keys(&ring), &t, AUD).is_ok());
}

#[test]
fn a_token_signed_before_the_rotation_verifies_while_its_key_is_kept_and_not_after() {
    let before = sign_with(&keys(&Keyring::single(OLD)), who(), now()).unwrap_or_default();
    let rotated = Keyring::new(NEW, &[OLD]);
    assert!(
        verify_with(&keys(&rotated), &before, AUD).is_ok(),
        "the previous key is still accepted"
    );
    let new_token = sign_with(&keys(&rotated), who(), now()).unwrap_or_default();
    assert_ne!(kid(&before), kid(&new_token), "new tokens get the new key");
    let dropped = keys(&Keyring::single(NEW));
    assert!(matches!(
        verify_with(&dropped, &before, AUD),
        Err(ApiError::InvalidToken)
    ));
    assert!(verify_with(&dropped, &new_token, AUD).is_ok());
}

#[test]
fn a_token_without_a_key_id_is_tried_against_every_key_and_a_wrong_id_is_refused() {
    let old_key = derive_key(OLD, "access-token");
    let plain = sign(&old_key, who(), now()).unwrap_or_default();
    assert_eq!(kid(&plain), None);
    assert!(verify_with(&keys(&Keyring::new(NEW, &[OLD])), &plain, AUD).is_ok());
    assert!(matches!(
        verify_with(&keys(&Keyring::single(NEW)), &plain, AUD),
        Err(ApiError::InvalidToken)
    ));
    // A token that names a key the keyring does not have is refused, even if another key could verify it.
    let named = sign_with(&keys(&Keyring::single(OLD)), who(), now()).unwrap_or_default();
    let other = keys(&Keyring::new(
        NEW,
        &[b"a third secret nobody uses..........."],
    ));
    assert!(matches!(
        verify_with(&other, &named, AUD),
        Err(ApiError::InvalidToken)
    ));
    let expired = sign_with(&keys(&Keyring::single(NEW)), who(), now() - 3600).unwrap_or_default();
    assert!(matches!(
        verify_with(&keys(&Keyring::single(NEW)), &expired, AUD),
        Err(ApiError::TokenExpired)
    ));
}
