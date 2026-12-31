//! What a provider flow needs from the network, as a trait, so the real client (`headla-net`, in the server crate) and a fake in
//! tests can both stand behind it, like the breached-password check does. A call that does not answer in time, or answers
//! too much, is an error: a provider that is down never blocks anything but its own sign-in.

use async_trait::async_trait;
use std::time::Duration;

/// How long to wait for a provider before the sign-in fails.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The most that is read from an answer (a key set or a discovery document is a few KB).
pub const MAX_BODY: usize = 1 << 20;

/// An answer: the status and the body as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: String,
}

#[async_trait]
pub trait ProviderHttp: Send + Sync {
    /// `GET url` with these headers.
    async fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<Answer, String>;
    /// `POST url` with `form` as `application/x-www-form-urlencoded`.
    async fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
        headers: &[(&str, String)],
    ) -> Result<Answer, String>;
}

/// No network: every call fails (a server that was not given a client, and the unit tests that never reach out).
#[derive(Debug)]
pub struct NoHttp;

#[async_trait]
impl ProviderHttp for NoHttp {
    async fn get(&self, _: &str, _: &[(&str, String)]) -> Result<Answer, String> {
        Err("no network client is set up for sign-in providers".into())
    }

    async fn post_form(
        &self,
        _: &str,
        _: &[(&str, &str)],
        _: &[(&str, String)],
    ) -> Result<Answer, String> {
        Err("no network client is set up for sign-in providers".into())
    }
}
