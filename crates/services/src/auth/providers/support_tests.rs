//! What the provider tests share: a scripted network, a provider's discovery document and settings, and the claims of an ID token.

use super::http::{Answer, ProviderHttp};
use super::{Kind, Preset, ProviderConfig};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Mutex;

pub(super) const ISSUER: &str = "https://idp.example.com";
pub(super) const CLIENT: &str = "client-123";

/// One call made: (method, address, form).
pub(super) type Call = (String, String, Vec<(String, String)>);

/// A network that answers from a script and remembers what it was asked: (method, address, form).
#[derive(Default)]
pub(super) struct FakeHttp {
    routes: Vec<(&'static str, String, u16, String)>,
    pub calls: Mutex<Vec<Call>>,
}

impl FakeHttp {
    pub fn answer(mut self, method: &'static str, url: &str, status: u16, body: Value) -> FakeHttp {
        self.routes
            .push((method, url.to_string(), status, body.to_string()));
        self
    }

    fn reply(
        &self,
        method: &str,
        url: &str,
        form: Vec<(String, String)>,
    ) -> Result<Answer, String> {
        if let Ok(mut c) = self.calls.lock() {
            c.push((method.into(), url.into(), form));
        }
        self.routes
            .iter()
            .find(|r| r.0 == method && r.1 == url)
            .map(|r| Answer {
                status: r.2,
                body: r.3.clone(),
            })
            .ok_or_else(|| format!("nothing answers {method} {url}"))
    }
}

#[async_trait]
impl ProviderHttp for FakeHttp {
    async fn get(&self, url: &str, _: &[(&str, String)]) -> Result<Answer, String> {
        self.reply("GET", url, vec![])
    }

    async fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
        _: &[(&str, String)],
    ) -> Result<Answer, String> {
        let form = form
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.reply("POST", url, form)
    }
}

pub(super) fn discovery() -> Value {
    json!({
        "issuer": ISSUER,
        "authorization_endpoint": format!("{ISSUER}/authorize"),
        "token_endpoint": format!("{ISSUER}/token"),
        "jwks_uri": format!("{ISSUER}/jwks"),
    })
}

/// A network that has the whole provider, answering the token endpoint with `tokens`.
pub(super) fn network(tokens: Value) -> FakeHttp {
    FakeHttp::default()
        .answer(
            "GET",
            &format!("{ISSUER}/.well-known/openid-configuration"),
            200,
            discovery(),
        )
        .answer(
            "GET",
            &format!("{ISSUER}/jwks"),
            200,
            headla_testkit::provider::jwks(),
        )
        .answer("POST", &format!("{ISSUER}/token"), 200, tokens)
}

pub(super) fn config() -> ProviderConfig {
    ProviderConfig {
        id: "oidc".into(),
        enabled: true,
        client_id: CLIENT.into(),
        client_secret: Some("shh".into()),
        issuer: ISSUER.into(),
        redirect_uri: "https://headla.example.com/auth/oidc/callback".into(),
        ..ProviderConfig::default()
    }
}

pub(super) fn preset() -> Preset {
    Preset {
        kind: Kind::Oidc,
        issuer: "",
        further_hosts: &[],
        scope: "openid email profile",
        tenant_issuers: false,
    }
}

/// The claims of a good ID token for the nonce `nonce`.
pub(super) fn claims(nonce: &str) -> Value {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    json!({
        "iss": ISSUER, "sub": "person-1", "aud": CLIENT, "exp": now + 600, "iat": now,
        "nonce": nonce, "email": "mara@example.com", "email_verified": true, "name": "Mara"
    })
}
