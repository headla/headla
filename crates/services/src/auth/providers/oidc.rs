//! The OpenID Connect conversation (OpenID Connect Core 1.0 section 3.1, Discovery 1.0; RFC 9700): read the provider's discovery
//! document, build the address to send the person to, exchange the code (with the PKCE verifier) for tokens and check the ID token:
//! its signature against the provider's key set, `iss`, `aud` (and `azp` when there are several), `exp`, and the `nonce` of the
//! flow. Only asymmetric signatures are accepted (RS, PS, ES): a token that says `none` or an HMAC is refused.

use super::http::ProviderHttp;
use super::{pkce, Fail, Preset, ProviderConfig};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde_json::Value;

/// What the discovery document says about the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Discovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
}

/// What an ID token proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Verified {
    pub issuer: String,
    pub subject: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub name: Option<String>,
    pub amr: Vec<String>,
}

#[cfg(test)]
impl Verified {
    /// The subject, the address, whether the provider checked it and the name, for a test to compare at once.
    pub(super) fn who(&self) -> (&str, Option<&str>, bool, Option<&str>) {
        (
            self.subject.as_str(),
            self.email.as_deref(),
            self.email_verified,
            self.name.as_deref(),
        )
    }
}

const ALGORITHMS: [Algorithm; 8] = [
    Algorithm::RS256,
    Algorithm::RS384,
    Algorithm::RS512,
    Algorithm::PS256,
    Algorithm::PS384,
    Algorithm::PS512,
    Algorithm::ES256,
    Algorithm::ES384,
];

fn web_address(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url.contains(char::is_whitespace)
}

fn text<'a>(doc: &'a Value, key: &str) -> Option<&'a str> {
    doc.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Read the discovery document of `issuer`. Its `issuer` must be the one it was asked at (OpenID Connect Discovery 1.0 section 4.3),
/// except for a provider whose issuer names the tenant (the document says `{tenantid}`).
pub(super) async fn discover(http: &dyn ProviderHttp, issuer: &str) -> Result<Discovery, Fail> {
    if !web_address(issuer) {
        return Err(Fail("the issuer is not a web address"));
    }
    let url = format!("{issuer}/.well-known/openid-configuration");
    let answer = http
        .get(&url, &[("Accept", "application/json".into())])
        .await
        .map_err(|_| Fail("discovery could not be reached"))?;
    if answer.status != 200 {
        return Err(Fail("discovery was refused"));
    }
    let doc: Value =
        serde_json::from_str(&answer.body).map_err(|_| Fail("discovery is not JSON"))?;
    let said = text(&doc, "issuer").ok_or(Fail("discovery has no issuer"))?;
    if said != issuer && !said.contains("{tenantid}") {
        return Err(Fail("discovery names another issuer"));
    }
    let endpoint = |key: &'static str| {
        text(&doc, key)
            .filter(|u| web_address(u))
            .map(str::to_string)
            .ok_or(Fail(key))
    };
    Ok(Discovery {
        issuer: said.to_string(),
        authorization_endpoint: endpoint("authorization_endpoint")?,
        token_endpoint: endpoint("token_endpoint")?,
        jwks_uri: endpoint("jwks_uri")?,
    })
}

/// The address to send the person to: the authorization code flow with PKCE `S256`, the `state` and the `nonce`.
pub(super) fn authorize_url(
    d: &Discovery,
    (cfg, preset): (&ProviderConfig, &Preset),
    (state, nonce, challenge): (&str, &str, &str),
) -> String {
    let query = pkce::query(&[
        ("response_type", "code"),
        ("client_id", &cfg.client_id),
        ("redirect_uri", &cfg.redirect_uri),
        ("scope", preset.scope),
        ("state", state),
        ("nonce", nonce),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
    ]);
    let glue = if d.authorization_endpoint.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{}{glue}{query}", d.authorization_endpoint)
}

/// Exchange the code for tokens and check the ID token. The client secret and the verifier go in the body of a request to the token
/// endpoint, never in an address.
pub(super) async fn exchange(
    http: &dyn ProviderHttp,
    d: &Discovery,
    (cfg, preset): (&ProviderConfig, &Preset),
    (code, verifier, nonce): (&str, &str, &str),
) -> Result<Verified, Fail> {
    let secret = cfg.client_secret.as_deref().unwrap_or("");
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", cfg.redirect_uri.as_str()),
        ("client_id", cfg.client_id.as_str()),
        ("code_verifier", verifier),
    ];
    if !secret.is_empty() {
        form.push(("client_secret", secret));
    }
    let answer = http
        .post_form(
            &d.token_endpoint,
            &form,
            &[("Accept", "application/json".into())],
        )
        .await
        .map_err(|_| Fail("the token endpoint could not be reached"))?;
    if answer.status != 200 {
        return Err(Fail("the token endpoint refused the code"));
    }
    let tokens: Value =
        serde_json::from_str(&answer.body).map_err(|_| Fail("the tokens are not JSON"))?;
    let id_token = text(&tokens, "id_token").ok_or(Fail("there is no ID token"))?;
    verify(http, d, (cfg, preset), id_token, nonce).await
}

/// Is the issuer of a token one of a tenant of Microsoft's sign-in (`https://login.microsoftonline.com/{tenant}/v2.0`)?
fn tenant_issuer(iss: &str, claims: &Value) -> bool {
    let Some(rest) = iss.strip_prefix("https://login.microsoftonline.com/") else {
        return false;
    };
    let Some(tenant) = rest.strip_suffix("/v2.0") else {
        return false;
    };
    !tenant.is_empty()
        && !tenant.contains(['/', '{'])
        && text(claims, "tid").is_none_or(|t| t == tenant)
}

async fn key_for(
    http: &dyn ProviderHttp,
    d: &Discovery,
    kid: Option<&str>,
) -> Result<DecodingKey, Fail> {
    let answer = http
        .get(&d.jwks_uri, &[("Accept", "application/json".into())])
        .await
        .map_err(|_| Fail("the key set could not be reached"))?;
    if answer.status != 200 {
        return Err(Fail("the key set was refused"));
    }
    let set: JwkSet =
        serde_json::from_str(&answer.body).map_err(|_| Fail("the key set is not valid"))?;
    let jwk = match kid {
        Some(kid) => set.find(kid),
        None if set.keys.len() == 1 => set.keys.first(),
        None => None,
    };
    DecodingKey::from_jwk(jwk.ok_or(Fail("no key of the set fits the token"))?)
        .map_err(|_| Fail("the key is not usable"))
}

/// Check an ID token and say what it proves.
async fn verify(
    http: &dyn ProviderHttp,
    d: &Discovery,
    (cfg, preset): (&ProviderConfig, &Preset),
    token: &str,
    nonce: &str,
) -> Result<Verified, Fail> {
    let header = decode_header(token).map_err(|_| Fail("the ID token is not valid"))?;
    if !ALGORITHMS.contains(&header.alg) {
        return Err(Fail(
            "the ID token is not signed with an accepted algorithm",
        ));
    }
    let key = key_for(http, d, header.kid.as_deref()).await?;
    let mut rules = Validation::new(header.alg);
    rules.set_audience(&[cfg.client_id.as_str()]);
    rules.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    rules.leeway = 60;
    if !preset.tenant_issuers {
        rules.set_issuer(&[d.issuer.as_str()]);
    }
    let claims = decode::<Value>(token, &key, &rules)
        .map_err(|_| Fail("the ID token does not pass"))?
        .claims;
    let iss = text(&claims, "iss").unwrap_or_default();
    if preset.tenant_issuers && !tenant_issuer(iss, &claims) {
        return Err(Fail("the ID token has an issuer of no tenant"));
    }
    if text(&claims, "nonce") != Some(nonce) {
        return Err(Fail("the nonce is not the one of this sign-in"));
    }
    let many = claims
        .get("aud")
        .and_then(Value::as_array)
        .is_some_and(|a| a.len() > 1);
    if many && text(&claims, "azp") != Some(cfg.client_id.as_str()) {
        return Err(Fail("the ID token was not issued to this client"));
    }
    let subject = text(&claims, "sub").ok_or(Fail("there is no subject"))?;
    // Some providers write the claim as the text "true".
    let verified = match claims.get("email_verified") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    };
    let amr = claims
        .get("amr")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Ok(Verified {
        issuer: iss.to_string(),
        subject: subject.to_string(),
        email: text(&claims, "email").map(str::to_string),
        email_verified: verified,
        name: text(&claims, "name").map(str::to_string),
        amr,
    })
}
