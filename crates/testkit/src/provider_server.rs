//! A fake sign-in provider that listens on this machine (issue #127): it speaks OpenID Connect (discovery, key set, token endpoint with
//! PKCE) and GitHub's OAuth (token endpoint, `/user`, `/user/emails`) the way the real ones do, so a test or the browser self-test
//! runs the whole flow against a real server. `approve` plays the person who agrees at the provider: it returns the address the
//! provider sends the browser back to. Nothing here is for production.

use crate::provider::{id_token, jwks};
use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Who the person at the provider is.
#[derive(Debug, Clone)]
pub struct Person {
    pub subject: String,
    pub email: Option<String>,
    /// OpenID: the `email_verified` claim. GitHub: whether the primary address is verified.
    pub email_verified: bool,
    pub name: String,
    /// The `amr` claim: how the person proved who they are at the provider.
    pub amr: Vec<String>,
}

impl Person {
    /// A person with a verified address.
    pub fn new(subject: &str, email: &str) -> Person {
        Person {
            subject: subject.into(),
            email: Some(email.into()),
            email_verified: true,
            name: "Test Person".into(),
            amr: vec![],
        }
    }
}

/// What the ID token says about the `nonce`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonceMode {
    /// The nonce of the request, as a provider does.
    Echo,
    /// Another nonce (a token made for another flow).
    Wrong,
    /// No nonce at all.
    Missing,
}

#[derive(Debug)]
struct Grant {
    person: Person,
    nonce: String,
    challenge: String,
}

#[derive(Debug)]
struct Inner {
    base: String,
    person: Person,
    nonce: NonceMode,
    browser_origin: Option<String>,
    grants: HashMap<String, Grant>,
    requests: Vec<Vec<(String, String)>>,
    count: u64,
}

type Shared = Arc<Mutex<Inner>>;

/// The running fake provider; it stops when this is dropped.
#[derive(Debug)]
pub struct FakeProvider {
    base: String,
    inner: Shared,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeProvider {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn lock(inner: &Shared) -> std::sync::MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|e| e.into_inner())
}

impl FakeProvider {
    /// Start the provider on a free port of this machine.
    pub async fn start() -> Result<FakeProvider, String> {
        let (listener, base) = crate::http::bind_here().await?;
        let inner = Arc::new(Mutex::new(Inner {
            base: base.clone(),
            person: Person::new("person-1", "person@example.com"),
            nonce: NonceMode::Echo,
            browser_origin: None,
            grants: HashMap::new(),
            requests: vec![],
            count: 0,
        }));
        let app = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/jwks", get(|| async { Json(jwks()) }))
            .route("/authorize", get(authorize))
            .route("/login/oauth/authorize", get(authorize))
            .route("/token", post(token))
            .route("/login/oauth/access_token", post(github_token))
            .route("/api/v3/user", get(github_user))
            .route("/api/v3/user/emails", get(github_emails))
            .with_state(inner.clone());
        let task = crate::http::serve_on(listener, app);
        Ok(FakeProvider { base, inner, task })
    }

    /// The address of the provider: the issuer of an OpenID provider, the base address of a GitHub server.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The person who signs in at the provider from now on.
    pub fn sign_in_as(&self, person: Person) {
        lock(&self.inner).person = person;
    }

    /// What the ID tokens say about the nonce from now on.
    pub fn nonce(&self, mode: NonceMode) {
        lock(&self.inner).nonce = mode;
    }

    /// Every request the token endpoints took, as the form pairs it carried.
    pub fn token_requests(&self) -> Vec<Vec<(String, String)>> {
        lock(&self.inner).requests.clone()
    }

    /// The person agrees at the provider: the address the provider sends the browser back to for the authorize address it was sent to.
    pub fn approve(&self, authorize_url: &str) -> Result<String, String> {
        let query = authorize_url.split_once('?').map_or("", |(_, q)| q);
        grant(&self.inner, query)
    }

    /// A browser that follows the authorize address is sent back at once, as by a provider where the person is signed in and has agreed.
    /// The callback address is rewritten to `origin` (the address the browser reaches the server at, which may differ from the public
    /// address the server was given).
    pub fn answer_browsers_at(&self, origin: &str) {
        lock(&self.inner).browser_origin = Some(origin.trim_end_matches('/').to_string());
    }
}

/// Make the code for an authorize request and give the address to send the browser back to.
fn grant(inner: &Shared, query: &str) -> Result<String, String> {
    let pairs: HashMap<String, String> = form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let get = |k: &str| pairs.get(k).cloned().ok_or(format!("no {k}"));
    if pairs.get("code_challenge_method").map(String::as_str) != Some("S256") {
        return Err("the request has no S256 challenge".into());
    }
    let mut state = lock(inner);
    state.count += 1;
    let code = format!("code-{}", state.count);
    let granted = Grant {
        person: state.person.clone(),
        nonce: pairs.get("nonce").cloned().unwrap_or_default(),
        challenge: get("code_challenge")?,
    };
    state.grants.insert(code.clone(), granted);
    let mut back = get("redirect_uri")?;
    if let Some(origin) = &state.browser_origin {
        let path = back
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('/'))
            .map_or("", |(_, path)| path);
        back = format!("{origin}/{path}");
    }
    let sent = form_urlencoded::byte_serialize(get("state")?.as_bytes()).collect::<String>();
    Ok(format!("{back}?code={code}&state={sent}"))
}

/// `GET /authorize` (and GitHub's): the browser is sent back with a code.
async fn authorize(State(s): State<Shared>, RawQuery(query): RawQuery) -> Response {
    match grant(&s, &query.unwrap_or_default()) {
        Ok(to) => (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

async fn discovery(State(s): State<Shared>) -> Json<Value> {
    let base = lock(&s).base.clone();
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/token"),
        "jwks_uri": format!("{base}/jwks"),
    }))
}

fn refuse(error: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response()
}

/// Take the code of a token request; the verifier must be the one whose digest was the challenge (RFC 7636 section 4.6).
fn redeem(s: &Shared, form: &HashMap<String, String>) -> Result<Grant, &'static str> {
    let mut inner = lock(s);
    inner
        .requests
        .push(form.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    let code = form.get("code").map_or("", String::as_str);
    let Some(grant) = inner.grants.remove(code) else {
        return Err("invalid_grant");
    };
    let verifier = form.get("code_verifier").map_or("", String::as_str);
    if verifier.is_empty() || headla_services::pkce_challenge(verifier) != grant.challenge {
        return Err("invalid_grant");
    }
    Ok(grant)
}

async fn token(State(s): State<Shared>, Form(form): Form<HashMap<String, String>>) -> Response {
    let grant = match redeem(&s, &form) {
        Ok(g) => g,
        Err(error) => return refuse(error),
    };
    let (base, mode) = {
        let inner = lock(&s);
        (inner.base.clone(), inner.nonce)
    };
    let p = &grant.person;
    let mut claims = json!({
        "iss": base,
        "sub": p.subject,
        "aud": form.get("client_id").cloned().unwrap_or_default(),
        "iat": 1_700_000_000u64,
        "exp": 9_999_999_999u64,
        "email_verified": p.email_verified,
        "name": p.name,
        "amr": p.amr,
    });
    if let Some(email) = &p.email {
        claims["email"] = json!(email);
    }
    match mode {
        NonceMode::Echo => claims["nonce"] = json!(grant.nonce),
        NonceMode::Wrong => claims["nonce"] = json!("another-flow"),
        NonceMode::Missing => {}
    }
    Json(json!({"id_token": id_token(&claims), "access_token": "unused", "token_type": "Bearer"}))
        .into_response()
}

async fn github_token(
    State(s): State<Shared>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    match redeem(&s, &form) {
        Ok(g) => Json(
            json!({"access_token": format!("gh-{}", g.person.subject), "token_type": "bearer"}),
        )
        .into_response(),
        Err(error) => refuse(error),
    }
}

/// The person a GitHub access token (`gh-<subject>`) is for.
fn holder(s: &Shared, headers: &HeaderMap) -> Option<Person> {
    let given = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = given.strip_prefix("Bearer ")?;
    let person = lock(s).person.clone();
    (token == format!("gh-{}", person.subject)).then_some(person)
}

async fn github_user(State(s): State<Shared>, headers: HeaderMap) -> Response {
    match holder(&s, &headers) {
        Some(p) => Json(json!({"id": p.subject.trim_start_matches("gh-").parse::<i64>().unwrap_or(1), "login": "tester", "name": p.name}))
            .into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

async fn github_emails(State(s): State<Shared>, headers: HeaderMap) -> Response {
    match holder(&s, &headers) {
        Some(p) => Json(json!([
            {"email": "noreply@users.example.com", "primary": false, "verified": true},
            {"email": p.email.unwrap_or_default(), "primary": true, "verified": p.email_verified},
        ]))
        .into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}
