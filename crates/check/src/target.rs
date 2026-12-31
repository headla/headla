//! The server under test: started in-process (its own schema and cache prefix)
//! or already running at a URL. API calls go through real HTTP routing either way.

use axum::body::Body;
use headla::{service_with, Started};
use http_body_util::BodyExt;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde_json::{json, Value};
use tower::ServiceExt;

#[path = "target_calls.rs"]
mod calls;

/// One API call: method, path with query, bearer token, JSON body.
pub struct Request {
    pub method: &'static str,
    pub path: String,
    pub token: Option<String>,
    pub body: Option<Value>,
    /// A body that is not JSON: its `Content-Type` and its bytes (an upload).
    pub raw: Option<(String, Vec<u8>)>,
    /// The client address the call comes from (None: the one the self-test has always used).
    pub peer: Option<std::net::SocketAddr>,
    /// More request headers, such as `Range` (issue #289).
    pub headers: Vec<(&'static str, String)>,
}

impl Request {
    pub fn new(method: &'static str, path: &str) -> Request {
        Request {
            method,
            path: path.to_string(),
            token: None,
            body: None,
            raw: None,
            peer: None,
            headers: vec![],
        }
    }
    /// One more request header.
    pub fn header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_string()));
        self
    }
    pub fn token(mut self, t: Option<&str>) -> Self {
        self.token = t.map(String::from);
        self
    }
    pub fn body(mut self, b: Value) -> Self {
        self.body = Some(b);
        self
    }
    /// A JSON body, or none for `Value::Null` (a GET or a DELETE written with the same call as the others).
    pub fn json(self, b: Value) -> Self {
        if b.is_null() {
            self
        } else {
            self.body(b)
        }
    }
    /// A body of bytes with its own `Content-Type`, in place of JSON.
    pub fn raw(mut self, content_type: String, bytes: Vec<u8>) -> Self {
        self.raw = Some((content_type, bytes));
        self
    }
    /// Send the call from this client address (`ip:port`). The in-process server counts a client's failed sign-ins
    /// per address, so a step that makes failures of its own sends them from an address of its own and leaves the
    /// others' budget alone. Only the in-process server reads it.
    pub fn sent_from(mut self, addr: &str) -> Self {
        self.peer = addr.parse().ok();
        self
    }
}

/// Status, the CORS header and the JSON body (Null when empty).
pub struct Response {
    pub status: u16,
    pub cors: String,
    pub content_type: String,
    pub text: String,
    /// The body as it came (the bytes of a file).
    pub bytes: Vec<u8>,
    pub body: Option<Value>,
    /// Every response header: (lower-case name, value).
    pub headers: Vec<(String, String)>,
}

impl Response {
    /// The first value of the response header `name` (in lower case), or "".
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, v)| v.as_str())
    }

    pub fn data(&self) -> &Value {
        self.body
            .as_ref()
            .and_then(|b| b.get("data"))
            .unwrap_or(&Value::Null)
    }
}

pub enum Target {
    Local(Box<Started>),
    Remote(String),
}

/// The path with its query percent-encoded (callers write `filter={"a":1}` as is).
pub(crate) fn encoded(path: &str) -> String {
    let Some((p, q)) = path.split_once('?') else {
        return path.to_string();
    };
    let mut ser = form_urlencoded::Serializer::new(String::new());
    for (k, v) in form_urlencoded::parse(q.as_bytes()) {
        ser.append_pair(&k, &v);
    }
    format!("{p}?{}", ser.finish())
}

fn http_request(r: &Request, uri: String) -> Option<axum::http::Request<Body>> {
    let mut b = axum::http::Request::builder().method(r.method).uri(uri);
    // The call of a page of another website, unless the step names the page itself.
    if !r
        .headers
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("origin"))
    {
        b = b.header("Origin", "https://example.org");
    }
    if let Some(t) = &r.token {
        b = b.header("Authorization", format!("Bearer {t}"));
    }
    for (name, value) in &r.headers {
        b = b.header(*name, value.as_str());
    }
    if let Some((kind, bytes)) = &r.raw {
        return b
            .header("Content-Type", kind.as_str())
            .body(Body::from(bytes.clone()))
            .ok();
    }
    let body = match &r.body {
        Some(v) => Body::from(v.to_string()),
        None => Body::empty(),
    };
    b.header("Content-Type", "application/json").body(body).ok()
}

async fn read(resp: axum::http::Response<impl axum::body::HttpBody>) -> Response {
    let status = resp.status().as_u16();
    let header = |n: &str| {
        resp.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string()
    };
    let headers = headla_testkit::http::header_pairs(resp.headers());
    let cors = header("access-control-allow-origin");
    let content_type = header("content-type");
    let bytes = resp
        .into_body()
        .collect()
        .await
        .map(|c| c.to_bytes())
        .unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).to_string();
    let body = serde_json::from_str(&text).ok();
    Response {
        status,
        cors,
        content_type,
        text,
        bytes: bytes.to_vec(),
        body,
        headers,
    }
}

fn failed(e: impl std::fmt::Display) -> Response {
    Response {
        status: 0,
        cors: String::new(),
        content_type: String::new(),
        text: e.to_string(),
        bytes: vec![],
        body: Some(json!({})),
        headers: vec![],
    }
}

impl Target {
    /// Call the API.
    pub async fn call(&self, r: Request) -> Response {
        match self {
            Target::Local(s) => {
                let Some(mut req) = http_request(&r, encoded(&r.path)) else {
                    return failed("bad request");
                };
                if let Some(peer) = r.peer {
                    req.extensions_mut()
                        .insert(axum::extract::ConnectInfo(peer));
                }
                match service_with(s.services.clone(), s.edge.clone())
                    .oneshot(req)
                    .await
                {
                    Ok(resp) => read(resp).await,
                    Err(never) => match never {},
                }
            }
            Target::Remote(base) => {
                let Some(req) = http_request(&r, format!("{base}{}", encoded(&r.path))) else {
                    return failed("bad request");
                };
                let client = Client::builder(TokioExecutor::new()).build_http();
                match client.request(req).await {
                    Ok(resp) => read(resp).await,
                    Err(e) => failed(e),
                }
            }
        }
    }

    /// Call the API as `token` (none: a visitor) with a JSON body, none for `Value::Null` (issue #503: the one helper of the steps).
    pub async fn send(
        &self,
        token: Option<&str>,
        method: &'static str,
        path: &str,
        body: Value,
    ) -> Response {
        self.call(Request::new(method, path).token(token).json(body))
            .await
    }

    /// Sign in and return the access token.
    pub async fn login(&self, email: &str, password: &str) -> Option<String> {
        let body = json!({"email": email, "password": password});
        let r = self
            .call(Request::new("POST", "/auth/login").body(body))
            .await;
        r.data()
            .get("access_token")
            .and_then(|v| v.as_str())
            .map(String::from)
    }

    /// The in-process server, for checks that read PostgreSQL or Redis directly.
    pub fn local(&self) -> Option<&Started> {
        match self {
            Target::Local(s) => Some(&**s),
            Target::Remote(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "target_tests.rs"]
mod tests;
