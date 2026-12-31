//! GitHub's OAuth 2.0 (RFC 6749, authorization code flow with PKCE `S256`), which has no ID token for people: after the code is
//! exchanged, the person is read from the API with the access token. The subject is the numeric id (a login can change hands). An
//! address counts as verified only when it is the primary address and GitHub lists it as verified (`/user/emails`).

use super::http::ProviderHttp;
use super::oidc::Verified;
use super::{pkce, Fail, ProviderConfig};
use serde_json::Value;

/// The address of the OAuth endpoints and of the API for a base address (`https://github.com` or an enterprise server).
pub(super) fn api_of(base: &str) -> String {
    if base == "https://github.com" {
        "https://api.github.com".into()
    } else {
        format!("{base}/api/v3")
    }
}

/// The address to send the person to.
pub(super) fn authorize_url(
    base: &str,
    cfg: &ProviderConfig,
    (state, challenge): (&str, &str),
) -> String {
    let query = pkce::query(&[
        ("client_id", &cfg.client_id),
        ("redirect_uri", &cfg.redirect_uri),
        ("scope", "read:user user:email"),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("allow_signup", "false"),
    ]);
    format!("{base}/login/oauth/authorize?{query}")
}

fn headers(token: &str) -> [(&'static str, String); 3] {
    [
        ("Authorization", format!("Bearer {token}")),
        ("Accept", "application/vnd.github+json".into()),
        ("User-Agent", "headla".into()),
    ]
}

async fn json_of(
    http: &dyn ProviderHttp,
    url: &str,
    token: &str,
    what: &'static str,
) -> Result<Value, Fail> {
    let answer = http
        .get(url, &headers(token))
        .await
        .map_err(|_| Fail(what))?;
    if answer.status != 200 {
        return Err(Fail(what));
    }
    serde_json::from_str(&answer.body).map_err(|_| Fail(what))
}

/// Exchange the code (with its verifier) for an access token, and read the person.
pub(super) async fn exchange(
    http: &dyn ProviderHttp,
    base: &str,
    cfg: &ProviderConfig,
    (code, verifier): (&str, &str),
) -> Result<Verified, Fail> {
    let secret = cfg.client_secret.as_deref().unwrap_or("");
    let form = [
        ("client_id", cfg.client_id.as_str()),
        ("client_secret", secret),
        ("code", code),
        ("redirect_uri", cfg.redirect_uri.as_str()),
        ("code_verifier", verifier),
    ];
    let url = format!("{base}/login/oauth/access_token");
    let answer = http
        .post_form(&url, &form, &[("Accept", "application/json".into())])
        .await
        .map_err(|_| Fail("the token endpoint could not be reached"))?;
    let tokens: Value =
        serde_json::from_str(&answer.body).map_err(|_| Fail("the tokens are not JSON"))?;
    // GitHub answers 200 with an `error` for a code it refuses.
    let token = tokens
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|t| answer.status == 200 && !t.is_empty())
        .ok_or(Fail("the token endpoint refused the code"))?;
    person(http, base, token).await
}

/// Read the person with the access token: the id, the name and the verified primary address.
async fn person(http: &dyn ProviderHttp, base: &str, token: &str) -> Result<Verified, Fail> {
    let api = api_of(base);
    let user = json_of(
        http,
        &format!("{api}/user"),
        token,
        "the person could not be read",
    )
    .await?;
    let id = user
        .get("id")
        .and_then(Value::as_i64)
        .ok_or(Fail("there is no id"))?;
    let emails = json_of(
        http,
        &format!("{api}/user/emails"),
        token,
        "the addresses could not be read",
    )
    .await?;
    let primary = emails.as_array().and_then(|list| {
        list.iter().find(|e| {
            e.get("primary").and_then(Value::as_bool) == Some(true)
                && e.get("verified").and_then(Value::as_bool) == Some(true)
        })
    });
    let name = user
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| user.get("login").and_then(Value::as_str));
    Ok(Verified {
        issuer: base.to_string(),
        subject: id.to_string(),
        email: primary
            .and_then(|e| e.get("email").and_then(Value::as_str))
            .map(str::to_string),
        email_verified: primary.is_some(),
        name: name.map(str::to_string),
        amr: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::super::support_tests::FakeHttp;
    use super::*;
    use serde_json::json;

    const BASE: &str = "https://git.example.com";

    fn cfg() -> ProviderConfig {
        ProviderConfig {
            id: "github".into(),
            client_id: "gh-client".into(),
            client_secret: Some("gh-secret".into()),
            redirect_uri: "https://headla.example.com/auth/github/callback".into(),
            ..ProviderConfig::default()
        }
    }

    fn network(emails: Value) -> FakeHttp {
        FakeHttp::default()
            .answer(
                "POST",
                &format!("{BASE}/login/oauth/access_token"),
                200,
                json!({"access_token": "tok"}),
            )
            .answer(
                "GET",
                &format!("{BASE}/api/v3/user"),
                200,
                json!({"id": 4242, "login": "mara", "name": "Mara L"}),
            )
            .answer("GET", &format!("{BASE}/api/v3/user/emails"), 200, emails)
    }

    #[tokio::test]
    async fn the_verified_primary_address_is_the_one_that_counts() {
        let emails = json!([
            {"email": "other@example.com", "primary": false, "verified": true},
            {"email": "mara@example.com", "primary": true, "verified": true}
        ]);
        let v = exchange(&network(emails), BASE, &cfg(), ("code", "verifier"))
            .await
            .unwrap_or_else(|e| panic!("{e:?}"));
        let who = ("4242", Some("mara@example.com"), true, Some("Mara L"));
        assert_eq!(v.who(), who);
    }

    #[tokio::test]
    async fn an_unverified_primary_address_is_no_address() {
        let emails = json!([{"email": "mara@example.com", "primary": true, "verified": false}]);
        let v = exchange(&network(emails), BASE, &cfg(), ("code", "verifier"))
            .await
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((v.email, v.email_verified), (None, false));
    }

    #[tokio::test]
    async fn the_verifier_goes_with_the_code_and_a_refused_code_fails() {
        let http = network(json!([]));
        let _ = exchange(&http, BASE, &cfg(), ("code", "the-verifier")).await;
        let calls = http.calls.lock().map(|c| c.clone()).unwrap_or_default();
        let form = calls
            .iter()
            .find(|c| c.0 == "POST")
            .map(|c| c.2.clone())
            .unwrap_or_default();
        assert!(form
            .iter()
            .any(|(k, v)| k == "code_verifier" && v == "the-verifier"));
        let refused = FakeHttp::default().answer(
            "POST",
            &format!("{BASE}/login/oauth/access_token"),
            200,
            json!({"error": "bad_verification_code"}),
        );
        assert!(exchange(&refused, BASE, &cfg(), ("code", "v"))
            .await
            .is_err());
    }

    #[test]
    fn the_address_asks_for_pkce_s256_and_the_state() {
        let url = authorize_url(BASE, &cfg(), ("st", "ch"));
        assert!(url.starts_with(&format!("{BASE}/login/oauth/authorize?")));
        for part in [
            "client_id=gh-client",
            "state=st",
            "code_challenge=ch",
            "code_challenge_method=S256",
        ] {
            assert!(url.contains(part), "{part}");
        }
        assert_eq!(api_of("https://github.com"), "https://api.github.com");
        // The host that the settings check when GitHub is turned on is the one that is called.
        let preset = crate::auth::methods::shared()
            .get("github")
            .and_then(|m| m.preset());
        let hosts = preset.map(|p| (api_of(p.issuer), p.further_hosts));
        assert_eq!(
            hosts,
            Some(("https://api.github.com".into(), &["api.github.com"][..]))
        );
    }
}
