//! The client of the benchmark: real HTTP to the server process, over connections that are kept and reused (the client that the
//! self-test uses opens a new connection for every call, which would measure the handshake and not the server).

use axum::body::Body;
use http_body_util::BodyExt;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde_json::Value;
use std::time::Instant;

/// What one call came to.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    /// From sending the request to the last byte of the answer, in milliseconds.
    pub ms: f64,
    pub bytes: Vec<u8>,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The JSON body, Null when it is not JSON.
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

/// The path with its query percent-encoded: the same encoder as the self-test's client.
pub(crate) use crate::target::encoded;

/// The server under test and who is asking.
#[derive(Clone)]
pub struct Api {
    client: Client<HttpConnector, Body>,
    pub base: String,
    pub token: Option<String>,
}

impl Api {
    pub fn new(base: &str) -> Api {
        Api {
            client: Client::builder(TokioExecutor::new()).build_http(),
            base: base.trim_end_matches('/').to_string(),
            token: None,
        }
    }

    pub fn with_token(&self, token: String) -> Api {
        Api {
            token: Some(token),
            ..self.clone()
        }
    }

    /// One call. A failure to connect or to read is status 0.
    pub async fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Answer {
        let mut b = axum::http::Request::builder()
            .method(method)
            .uri(format!("{}{}", self.base, encoded(path)))
            .header("Content-Type", "application/json");
        if let Some(t) = &self.token {
            b = b.header("Authorization", format!("Bearer {t}"));
        }
        let payload = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        let Ok(req) = b.body(payload) else {
            return Answer {
                status: 0,
                ms: 0.0,
                bytes: vec![],
            };
        };
        let started = Instant::now();
        let (status, bytes) = match self.client.request(req).await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let bytes = resp
                    .into_body()
                    .collect()
                    .await
                    .map(|c| c.to_bytes().to_vec())
                    .unwrap_or_default();
                (status, bytes)
            }
            Err(_) => (0, vec![]),
        };
        Answer {
            status,
            ms: started.elapsed().as_secs_f64() * 1000.0,
            bytes,
        }
    }

    /// Sign in and return a client that carries the access token.
    pub async fn sign_in(&self, email: &str, password: &str) -> Result<Api, String> {
        let body = serde_json::json!({"email": email, "password": password});
        let a = self.call("POST", "/auth/login", Some(&body)).await;
        a.json()["data"]["access_token"]
            .as_str()
            .map(|t| self.with_token(t.to_string()))
            .ok_or_else(|| {
                format!(
                    "could not sign in to the server under test (status {})",
                    a.status
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_with_json_in_it_becomes_a_valid_address() {
        let e = encoded("/items/x?filter={\"status\":{\"_eq\":\"a b\"}}&limit=25");
        assert!(e.starts_with("/items/x?filter=%7B%22status%22"), "{e}");
        assert!(e.contains("limit=25") && !e.contains(' ') && !e.contains('{'));
        assert!(e.parse::<axum::http::Uri>().is_ok());
        assert_eq!(encoded("/items/1"), "/items/1");
    }
}
