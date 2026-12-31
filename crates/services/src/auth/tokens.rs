//! JWT access tokens (HS256) and digests of refresh and API tokens.
//!
//! An access token has an explicit type, `at+jwt` (RFC 9068, RFC 8725 section 3.11), and an
//! audience, the public address of this project (RFC 8725 section 3.9, RFC 7519 section
//! 4.1.3). The key is derived from the server secret and used for nothing else (RFC 8725
//! section 3.5; OWASP JSON Web Token Cheat Sheet, "MAC"). `verify` refuses any other
//! algorithm, type, issuer or audience, and a token without an expiry.
//!
//! Keys have ids (the `kid` header, RFC 7515 section 4.1.4): a token is signed with the current
//! key and names it, and is checked with the key it names, which may be a previous one after a
//! rotation. A token without a `kid` is tried against every key. An access token lives minutes, so
//! tokens need no migration: those signed with a previous key run out, and new ones get the new key.

use headla_core::*;
use headla_secrets::{derive_key, Keyring};
use jsonwebtoken::{errors::ErrorKind, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ISSUER: &str = "headla";
/// The JWT type of an access token (RFC 9068 section 2.1).
const TYPE: &str = "at+jwt";

/// Seconds since the Unix epoch (0 if the clock is before 1970).
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    roles: Vec<String>,
    /// The sign-in session this token belongs to.
    #[serde(default)]
    sid: String,
    /// The user's token version when this token was made.
    #[serde(default)]
    tv: i64,
    iss: String,
    /// Who the token is for: the public address of this project.
    aud: String,
    iat: i64,
    exp: i64,
}

/// What a valid access token says: who, in which session, and which token version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub user: String,
    pub session: String,
    pub version: i64,
}

/// The facts an access token is made from.
pub struct Subject<'a> {
    pub user: &'a str,
    pub roles: Vec<String>,
    pub session: &'a str,
    pub version: i64,
    /// Who the token is for (the public address of the project).
    pub audience: &'a str,
}

/// SHA-256 (hex) of a refresh or API token: only this is stored.
pub fn token_digest(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The keys of access tokens: one derived from each secret of the keyring, current first, each
/// with the id of its secret.
#[derive(Clone)]
pub struct TokenKeys {
    keys: Vec<(String, [u8; 32])>,
}

impl TokenKeys {
    pub fn new(ring: &Keyring) -> TokenKeys {
        let keys = ring
            .all()
            .iter()
            .map(|k| (k.id().to_string(), derive_key(k.secret(), "access-token")))
            .collect();
        TokenKeys { keys }
    }
}

/// A signed access token for `who`, with the current key of `keys`, which it names in `kid`.
pub fn sign_with(keys: &TokenKeys, who: Subject<'_>, now: i64) -> ApiResult<String> {
    let (id, key) = &keys.keys[0];
    sign_by(key, Some(id), who, now)
}

/// A signed access token for `who`, valid for ACCESS_TOKEN_TTL_MS. `secret` is the access-token
/// key derived from the server secret; the token names no key id.
#[cfg(test)]
pub fn sign(secret: &[u8], who: Subject<'_>, now: i64) -> ApiResult<String> {
    sign_by(secret, None, who, now)
}

fn sign_by(secret: &[u8], kid: Option<&str>, who: Subject<'_>, now: i64) -> ApiResult<String> {
    let claims = Claims {
        sub: who.user.into(),
        roles: who.roles,
        sid: who.session.into(),
        tv: who.version,
        iss: ISSUER.into(),
        aud: who.audience.into(),
        iat: now,
        exp: now + ACCESS_TOKEN_TTL_MS / 1000,
    };
    let key = EncodingKey::from_secret(secret)
        .map_err(|e| ApiError::internal(format!("bad signing key: {e}")))?;
    let mut header = Header::new(Algorithm::HS256);
    header.typ = Some(TYPE.into());
    header.kid = kid.map(String::from);
    jsonwebtoken::encode(&header, &claims, &key)
        .map_err(|e| ApiError::internal(format!("could not sign token: {e}")))
}

/// Is `typ` the access-token type? The media type is compared without case and the
/// `application/` prefix may be left out (RFC 7515 section 4.1.9).
fn is_access_type(typ: Option<&str>) -> bool {
    let lower = typ.unwrap_or("").to_ascii_lowercase();
    lower.strip_prefix("application/").unwrap_or(&lower) == TYPE
}

/// [`verify`] with the key the token names (`kid`), or with every key when it names none. A `kid`
/// that is not in the keyring is an invalid token.
pub fn verify_with(keys: &TokenKeys, token: &str, audience: &str) -> ApiResult<Verified> {
    let header = jsonwebtoken::decode_header(token).map_err(|_| ApiError::invalid_token())?;
    let mut candidates = keys
        .keys
        .iter()
        .filter(|(id, _)| header.kid.as_ref().is_none_or(|kid| kid == id));
    candidates
        .find_map(|(_, key)| match verify(key, token, audience) {
            Err(ApiError::InvalidToken) => None,
            other => Some(other),
        })
        .unwrap_or_else(|| Err(ApiError::invalid_token()))
}

/// The user, session and token version of a valid access token for `audience`: signature,
/// algorithm, type, issuer, audience and expiry are checked; whether the session and version
/// are still current is for the caller.
pub fn verify(secret: &[u8], token: &str, audience: &str) -> ApiResult<Verified> {
    let header = jsonwebtoken::decode_header(token).map_err(|_| ApiError::invalid_token())?;
    if !is_access_type(header.typ.as_deref()) {
        return Err(ApiError::invalid_token());
    }
    let mut v = Validation::new(Algorithm::HS256);
    v.set_issuer(&[ISSUER]);
    v.set_audience(&[audience]);
    v.set_required_spec_claims(&["exp", "iss", "aud"]);
    v.leeway = 0;
    let key = DecodingKey::from_secret(secret)
        .map_err(|e| ApiError::internal(format!("bad signing key: {e}")))?;
    match jsonwebtoken::decode::<Claims>(token, &key, &v) {
        Ok(data) if !data.claims.sid.is_empty() => Ok(Verified {
            user: data.claims.sub,
            session: data.claims.sid,
            version: data.claims.tv,
        }),
        Ok(_) => Err(ApiError::invalid_token()),
        Err(e) if matches!(e.kind(), ErrorKind::ExpiredSignature) => Err(ApiError::token_expired()),
        Err(_) => Err(ApiError::invalid_token()),
    }
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "token_keys_tests.rs"]
mod key_tests;
