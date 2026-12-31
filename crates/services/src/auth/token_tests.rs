//! Tests of the access token: signing, the pinned algorithm, issuer, audience, type and expiry
//! (RFC 8725, RFC 9068, OWASP JSON Web Token Cheat Sheet).

use super::*;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";
const AUD: &str = "https://cms.example.com";

/// The claims of a token that is right in every way but its signature: the tests sign them with a key or an algorithm of
/// their own.
fn good_claims() -> serde_json::Value {
    serde_json::json!({
        "sub": "u1", "roles": [], "sid": "s1", "tv": 0, "iss": ISSUER, "aud": AUD,
        "iat": now(), "exp": now() + 600
    })
}

/// `verify` for the audience of these tests.
fn verify(key: &[u8], token: &str) -> ApiResult<Verified> {
    super::verify(key, token, AUD)
}

fn who(user: &str, version: i64) -> Subject<'_> {
    Subject {
        user,
        roles: vec!["authenticated".into()],
        session: "s1",
        version,
        audience: AUD,
    }
}

#[test]
fn signed_tokens_verify_and_expire() {
    let now = now();
    let t = sign(KEY, who("u1", 0), now).unwrap_or_default();
    assert_eq!(t.split('.').count(), 3, "a JWT has three parts");
    let seen = verify(KEY, &t).ok();
    assert_eq!(
        seen,
        Some(Verified {
            user: "u1".into(),
            session: "s1".into(),
            version: 0
        })
    );
    assert!(matches!(
        verify(b"another key, long enough!!", &t),
        Err(ApiError::InvalidToken)
    ));
    let old = sign(KEY, who("u1", 0), now - 3600).unwrap_or_default();
    assert!(matches!(verify(KEY, &old), Err(ApiError::TokenExpired)));
    assert_eq!(token_digest("abc").len(), 64);
}

#[test]
fn the_token_carries_the_version_it_was_made_with() {
    let now = now();
    let v0 = sign(KEY, who("u1", 0), now).unwrap_or_default();
    let v3 = sign(KEY, who("u1", 3), now).unwrap_or_default();
    assert_eq!(verify(KEY, &v0).map(|v| v.version).ok(), Some(0));
    assert_eq!(verify(KEY, &v3).map(|v| v.version).ok(), Some(3));
}

/// Base64url without padding (RFC 7515 section 2), for building tokens by hand.
fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// The payload part of a valid token.
fn payload_of(token: &str) -> String {
    token.split('.').nth(1).unwrap_or_default().to_string()
}

#[test]
fn the_header_names_the_one_pinned_algorithm() {
    // RFC 8725 section 3.2: only the algorithm we use is accepted; HS256 is that one.
    let t = sign(KEY, who("u1", 0), now()).unwrap_or_default();
    let header = t.split('.').next().unwrap_or_default();
    assert_eq!(header, b64(br#"{"typ":"at+jwt","alg":"HS256"}"#));
}

#[test]
fn a_token_with_the_none_algorithm_is_refused() {
    // RFC 8725 section 3.1 and 2.1: an unsecured JWS must never be accepted.
    let t = sign(KEY, who("u1", 0), now()).unwrap_or_default();
    for header in [
        r#"{"alg":"none","typ":"JWT"}"#,
        r#"{"alg":"None","typ":"JWT"}"#,
        r#"{"alg":"NONE"}"#,
    ] {
        let forged = format!("{}.{}.", b64(header.as_bytes()), payload_of(&t));
        assert!(
            matches!(verify(KEY, &forged), Err(ApiError::InvalidToken)),
            "{header}"
        );
    }
    // Even a made-up signature on an unsecured header does not help.
    let forged = format!(
        "{}.{}.{}",
        b64(br#"{"alg":"none"}"#),
        payload_of(&t),
        b64(b"sig")
    );
    assert!(verify(KEY, &forged).is_err());
}

#[test]
fn other_algorithms_are_refused_even_with_the_right_key() {
    // RFC 8725 section 3.1: the algorithm of the header must be one the application allows.
    use jsonwebtoken::{Algorithm, EncodingKey, Header};
    let claims = good_claims();
    let key = EncodingKey::from_secret(KEY).ok();
    for alg in [Algorithm::HS384, Algorithm::HS512] {
        let Some(key) = &key else { return };
        let t = jsonwebtoken::encode(&Header::new(alg), &claims, key).unwrap_or_default();
        assert!(
            matches!(verify(KEY, &t), Err(ApiError::InvalidToken)),
            "{alg:?}"
        );
    }
    // A public-key algorithm name with a MAC made from the same key: the classic confusion.
    let confused = format!(
        "{}.{}.{}",
        b64(br#"{"alg":"RS256","typ":"JWT"}"#),
        b64(claims.to_string().as_bytes()),
        b64(b"not a signature")
    );
    assert!(verify(KEY, &confused).is_err());
}

#[test]
fn a_changed_payload_or_a_key_in_the_header_does_not_get_a_token_accepted() {
    use jsonwebtoken::{Algorithm, EncodingKey, Header};
    let t = sign(KEY, who("u1", 0), now()).unwrap_or_default();
    let parts: Vec<&str> = t.split('.').collect();
    let other = sign(KEY, who("u2", 0), now()).unwrap_or_default();
    let swapped = format!("{}.{}.{}", parts[0], payload_of(&other), parts[2]);
    assert!(
        verify(KEY, &swapped).is_err(),
        "payload of another token, same signature"
    );
    // ASVS V9.1.3: the key comes from our configuration, never from
    // a `jwk` or `jku` header of the token.
    let attacker = b"an attacker's own key, long enough";
    let mut header = Header::new(Algorithm::HS256);
    header.jku = Some("https://attacker.example/keys.json".into());
    let claims = good_claims();
    let Ok(key) = EncodingKey::from_secret(attacker) else {
        return;
    };
    let forged = jsonwebtoken::encode(&header, &claims, &key).unwrap_or_default();
    assert!(matches!(verify(KEY, &forged), Err(ApiError::InvalidToken)));
}

/// A token made by hand with the right key: the header type and the claims are the caller's.
fn made(typ: Option<&str>, claims: serde_json::Value) -> String {
    use jsonwebtoken::{Algorithm, EncodingKey, Header};
    let Ok(key) = EncodingKey::from_secret(KEY) else {
        return String::new();
    };
    let mut header = Header::new(Algorithm::HS256);
    header.typ = typ.map(String::from);
    jsonwebtoken::encode(&header, &claims, &key).unwrap_or_default()
}

fn claims(iss: &str, aud: Option<&str>, exp: i64) -> serde_json::Value {
    let mut c = serde_json::json!({"sub": "u1", "roles": [], "sid": "s1", "tv": 0,
                                   "iss": iss, "iat": now(), "exp": exp});
    if let Some(a) = aud {
        c["aud"] = serde_json::json!(a);
    }
    c
}

#[test]
fn the_issuer_and_the_expiry_are_checked() {
    // RFC 7519 section 4.1.1 (iss) and 4.1.4 (exp); RFC 8725 section 3.8.
    let ok = made(Some("at+jwt"), claims(ISSUER, Some(AUD), now() + 600));
    assert!(verify(KEY, &ok).is_ok());
    let other = made(
        Some("at+jwt"),
        claims("someone else", Some(AUD), now() + 600),
    );
    assert!(matches!(verify(KEY, &other), Err(ApiError::InvalidToken)));
    let old = made(Some("at+jwt"), claims(ISSUER, Some(AUD), now() - 5));
    assert!(matches!(verify(KEY, &old), Err(ApiError::TokenExpired)));
}

#[test]
fn a_token_for_another_audience_or_without_one_is_refused() {
    // RFC 8725 section 3.9 and RFC 7519 section 4.1.3; ASVS 5.0.0 V9.2.3.
    let t = sign(KEY, who("u1", 0), now()).unwrap_or_default();
    assert!(matches!(
        super::verify(KEY, &t, "https://another.example.com"),
        Err(ApiError::InvalidToken)
    ));
    assert!(matches!(
        super::verify(KEY, &t, "https://cms.example.com/"),
        Err(ApiError::InvalidToken)
    ));
    let none = made(Some("at+jwt"), claims(ISSUER, None, now() + 600));
    assert!(matches!(verify(KEY, &none), Err(ApiError::InvalidToken)));
    let wrong = made(
        Some("at+jwt"),
        claims(ISSUER, Some("https://x.example"), now() + 600),
    );
    assert!(matches!(verify(KEY, &wrong), Err(ApiError::InvalidToken)));
}

#[test]
fn a_token_of_another_type_is_refused_and_the_type_is_compared_as_a_media_type() {
    // RFC 8725 section 3.11 and 3.12; RFC 7515 section 4.1.9; ASVS 5.0.0 V9.2.2.
    let c = || claims(ISSUER, Some(AUD), now() + 600);
    for typ in [
        None,
        Some("JWT"),
        Some("jwt"),
        Some("logout+jwt"),
        Some("at+jwt+x"),
    ] {
        let t = made(typ, c());
        assert!(
            matches!(verify(KEY, &t), Err(ApiError::InvalidToken)),
            "{typ:?}"
        );
    }
    for typ in ["at+jwt", "AT+JWT", "application/at+jwt"] {
        assert!(verify(KEY, &made(Some(typ), c())).is_ok(), "{typ}");
    }
}

#[test]
fn a_token_without_an_expiry_is_refused() {
    // RFC 8725 section 3.8 (validate claims) and ASVS 5.0.0 V9.2.1.
    let mut c = claims(ISSUER, Some(AUD), 0);
    if let Some(o) = c.as_object_mut() {
        o.remove("exp");
    }
    assert!(matches!(
        verify(KEY, &made(Some("at+jwt"), c)),
        Err(ApiError::InvalidToken)
    ));
}

#[test]
fn a_token_without_a_session_is_not_valid() {
    let now = now();
    let none = Subject {
        session: "",
        ..who("u1", 0)
    };
    let t = sign(KEY, none, now).unwrap_or_default();
    assert!(matches!(verify(KEY, &t), Err(ApiError::InvalidToken)));
}
