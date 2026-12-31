//! A stand-in for the service that knows leaked passwords (`GET /range/{prefix}`) on this machine: it answers every prefix with one
//! listing and keeps what it was asked. The tests of the server and the self-test ask it, so none of them calls the real service.

use crate::http::{bind_here, serve_on};
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::Router;
use std::sync::{Arc, Mutex};

/// One question: the prefix and the `Add-Padding` header.
type Asked = (String, String);

/// A running stand-in; it stops listening when it is dropped.
#[derive(Debug)]
pub struct RangeService {
    /// Where it listens (`http://127.0.0.1:<port>`), the value of `HEADLA_PWNED_URL`.
    pub url: String,
    asked: Arc<Mutex<Vec<Asked>>>,
    task: tokio::task::JoinHandle<()>,
}

impl RangeService {
    /// Listen on a free port and answer every prefix with `status` and `listing` (lines `<digest suffix>:<count>`).
    pub async fn start(listing: &str, status: StatusCode) -> Result<RangeService, String> {
        let asked: Arc<Mutex<Vec<Asked>>> = Arc::default();
        let (seen, listing) = (asked.clone(), listing.to_string());
        let answer = move |Path(prefix): Path<String>, headers: HeaderMap| async move {
            let padding = headers.get("add-padding").and_then(|v| v.to_str().ok());
            if let Ok(mut seen) = seen.lock() {
                seen.push((prefix, padding.unwrap_or("").to_string()));
            }
            (status, listing)
        };
        let (listener, url) = bind_here().await?;
        let task = serve_on(
            listener,
            Router::new().route("/range/{prefix}", get(answer)),
        );
        Ok(RangeService { url, asked, task })
    }

    /// Every question so far, oldest first.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().map(|a| a.clone()).unwrap_or_default()
    }
}

impl Drop for RangeService {
    fn drop(&mut self) {
        self.task.abort();
    }
}
