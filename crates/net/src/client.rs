//! The outbound HTTPS client: one connector (rustls with the system's root certificates, `https://` and, for
//! a test or a machine of the operator, `http://`), one request path and a limit on how much of an answer is
//! read. A caller says where, what headers and what body, and gets the status and the (limited) body back;
//! what a status means and what to say about a failure is the caller's. Without root certificates there is
//! no client, and every call fails with [`SendError::NoRoots`]. No call goes to an address that Headla never calls
//! (`headla_core::net::outbound`), whether the address names it or a host name leads to it (`resolver`), and none to a host outside the
//! ones the client is made for (`headla_core::net::hosts`).

use crate::reading::Reading;
use crate::resolver::{check_literal, refused, resolve, system, Lookup, Resolver};
use bytes::Bytes;
use headla_core::net::hosts::OutboundHosts;
use headla_core::net::outbound::Unsuitable;
use http::StatusCode;
use http_body_util::Full;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client as HyperClient;
use hyper_util::rt::TokioExecutor;
use std::sync::Arc;

type Inner = HyperClient<HttpsConnector<HttpConnector<Resolver>>, Full<Bytes>>;

/// An outbound HTTPS client.
pub struct Client {
    /// None when the system has no root certificates (https cannot be checked then).
    inner: Option<Inner>,
    /// The hosts it calls: the list of the operator, or the one host of a variable of its own.
    hosts: OutboundHosts,
}

impl std::fmt::Debug for Client {
    /// Names the type only.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// The system has no root certificates to check https with.
    NoRoots,
    /// The address or a header is not valid.
    Request(String),
    /// The machine could not be reached, is one that Headla does not call, or the connection broke.
    Unreachable(String),
}

/// An answer: its status, its headers and what was read of its body (the error says why not).
#[derive(Debug)]
pub struct Response {
    pub status: StatusCode,
    pub headers: http::HeaderMap,
    pub body: Result<Vec<u8>, String>,
}

/// Why a call that was sent got no answer; a refusal of the resolver is said in its own words.
fn why_unreachable(error: &hyper_util::client::legacy::Error) -> String {
    if refused(error) {
        Unsuitable.to_string()
    } else {
        error.to_string()
    }
}

impl Client {
    /// A client that calls `hosts` and no other.
    pub fn new(hosts: OutboundHosts) -> Client {
        Client::with_lookup(hosts, Arc::new(system))
    }

    /// The same, but it looks host names up with `lookup` and not with the operating system (a test says where a name leads).
    pub fn with_lookup(hosts: OutboundHosts, lookup: Lookup) -> Client {
        let service = tower::service_fn(move |name| resolve(lookup.clone(), name));
        let mut http = HttpConnector::new_with_resolver(Resolver::new(service));
        // The connector around it handles `https://`.
        http.enforce_http(false);
        let inner = HttpsConnectorBuilder::new()
            .with_native_roots()
            .map(|b| b.https_or_http().enable_http1().wrap_connector(http))
            .map(|connector| HyperClient::builder(TokioExecutor::new()).build(connector))
            .ok();
        Client { inner, hosts }
    }

    /// `GET url`.
    pub async fn get(
        &self,
        url: &str,
        headers: &[(&str, String)],
        max_body: usize,
    ) -> Result<Response, SendError> {
        self.send("GET", url, headers, Vec::new(), max_body).await
    }

    /// `POST url` with `body`.
    pub async fn post(
        &self,
        url: &str,
        headers: &[(&str, String)],
        body: String,
        max_body: usize,
    ) -> Result<Response, SendError> {
        self.send("POST", url, headers, body.into_bytes(), max_body)
            .await
    }

    /// Any `method` with a body of bytes (`PUT`, `DELETE`, ...): what the storage drivers send.
    pub async fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
        max_body: usize,
    ) -> Result<Response, SendError> {
        self.send_within(method, url, headers, body, |_, _| Reading::Whole(max_body))
            .await
    }

    /// [`send`](Self::send) where `reading` picks from the status and the headers of the answer how much of its body is read, before that.
    pub async fn send_within(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
        reading: impl FnOnce(StatusCode, &http::HeaderMap) -> Reading + Send,
    ) -> Result<Response, SendError> {
        let mut request = http::Request::builder().method(method).uri(url);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let request = request
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| SendError::Request(e.to_string()))?;
        let host = request.uri().host().unwrap_or_default();
        self.hosts
            .check(host)
            .map_err(|refused| SendError::Unreachable(refused.to_string()))?;
        check_literal(host).map_err(|refused| SendError::Unreachable(refused.to_string()))?;
        let client = self.inner.as_ref().ok_or(SendError::NoRoots)?;
        let answer = client
            .request(request)
            .await
            .map_err(|e| SendError::Unreachable(why_unreachable(&e)))?;
        let status = answer.status();
        let headers = answer.headers().clone();
        let body = reading(status, &headers).read(answer.into_body()).await;
        Ok(Response {
            status,
            headers,
            body,
        })
    }
}
