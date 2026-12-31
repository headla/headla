//! The SMTP transport: the message goes through the server of the mail settings, over TLS, STARTTLS or in
//! the clear (for this machine only: the mailer refuses the rest before it gets here). The name of the server is looked up here, and the
//! connection goes to one of the addresses that Headla may call (`headla_core::net::outbound`): a name cannot change between the check
//! and the call. The certificate is still checked for the name.

use super::{build, MailTransport};
use crate::{MailError, Rendered};
use async_trait::async_trait;
use headla_core::net::outbound::suitable;
use headla_core::MailSettings;
use lettre::transport::smtp::authentication::{Credentials, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::transport::smtp::Error;
use lettre::Message;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// How long to wait for the mail server.
const SMTP_TIMEOUT: Duration = Duration::from_secs(20);

/// Send the message through the SMTP server of `settings`. A refusal for good
/// (a bad address, a wrong password) is `Refused`; a server that can't be reached,
/// is one that Headla does not call or answers with a passing problem is `Unreachable`.
pub async fn send_smtp(
    settings: &MailSettings,
    password: Option<&str>,
    to: &str,
    r: &Rendered,
) -> Result<(), MailError> {
    let message = build(&settings.from, to, r)?;
    let found = tokio::net::lookup_host((settings.host.as_str(), settings.port))
        .await
        .map_err(|e| MailError::Unreachable(e.to_string()))?
        .map(|address| address.ip())
        .collect();
    send_found(settings, password, &message, found).await
}

/// Send the message through the server of `settings`, whose host leads to the addresses `found`.
async fn send_found(
    settings: &MailSettings,
    password: Option<&str>,
    message: &Message,
    found: Vec<IpAddr>,
) -> Result<(), MailError> {
    let addresses: Vec<SocketAddr> = suitable(found)
        .map_err(|refused| MailError::Unreachable(refused.to_string()))?
        .into_iter()
        .map(|ip| SocketAddr::new(ip, settings.port))
        .collect();
    exchange(settings, password, message, &addresses)
        .await
        .map_err(|e| {
            if e.is_permanent() {
                MailError::Refused(e.to_string())
            } else {
                MailError::Unreachable(e.to_string())
            }
        })
}

/// Connect, sign in when there is a user name, hand the message over and say goodbye.
async fn exchange(
    settings: &MailSettings,
    password: Option<&str>,
    message: &Message,
    addresses: &[SocketAddr],
) -> Result<(), Error> {
    let mut server = connect(settings, addresses).await?;
    if !settings.username.is_empty() {
        let credentials = Credentials::new(
            settings.username.clone(),
            password.unwrap_or("").to_string(),
        );
        server.auth(DEFAULT_MECHANISMS, &credentials).await?;
    }
    server
        .send(message.envelope(), &message.formatted())
        .await?;
    server.abort().await;
    Ok(())
}

/// A connection to the first of `addresses` that answers, encrypted as `settings` say; the certificate has to be the host's.
async fn connect(
    settings: &MailSettings,
    addresses: &[SocketAddr],
) -> Result<AsyncSmtpConnection, Error> {
    let hello = ClientId::default();
    let certificate = || TlsParameters::new(settings.host.clone());
    let open = |tls: Option<TlsParameters>| {
        AsyncSmtpConnection::connect_tokio1(addresses, Some(SMTP_TIMEOUT), &hello, tls, None)
    };
    match settings.security.as_str() {
        "tls" => open(Some(certificate()?)).await,
        "starttls" => {
            let mut server = open(None).await?;
            server.starttls(certificate()?, &hello).await?;
            Ok(server)
        }
        _ => open(None).await,
    }
}

/// The SMTP transport of one set of mail settings and the opened password.
#[derive(Clone)]
pub struct SmtpTransport {
    settings: MailSettings,
    password: Option<String>,
}

impl std::fmt::Debug for SmtpTransport {
    /// Names the type only: it holds the password of the mail server.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmtpTransport").finish_non_exhaustive()
    }
}

impl SmtpTransport {
    pub fn new(settings: MailSettings, password: Option<String>) -> SmtpTransport {
        SmtpTransport { settings, password }
    }
}

#[async_trait]
impl MailTransport for SmtpTransport {
    async fn send(&self, to: &str, r: &Rendered) -> Result<(), MailError> {
        send_smtp(&self.settings, self.password.as_deref(), to, r).await
    }
}

#[cfg(test)]
#[path = "smtp_tests.rs"]
mod tests;
