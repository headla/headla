//! The ways a message leaves: SMTP (`smtp`), and a log transport for development (`log`) that writes it to the log
//! and to a folder (`target/mail-outbox`), so no mail server is needed. Each is one module behind the
//! [`MailTransport`] trait; the mailer picks one from its mode. What both need, the message as lettre builds
//! it, is here.

mod log;
mod smtp;

pub use self::log::{send_log, LogTransport};
pub use self::smtp::{send_smtp, SmtpTransport};

use crate::{brand, MailError, Rendered};
use async_trait::async_trait;
use lettre::message::{Mailbox, MultiPart, SinglePart};
use lettre::Message;

/// A way to deliver a rendered message.
#[async_trait]
pub trait MailTransport: Send + Sync {
    /// Hand the message to the transport, for the address `to`.
    async fn send(&self, to: &str, r: &Rendered) -> Result<(), MailError>;
}

/// The input is named escaped (`{text:?}`), so a line break in it cannot split a log line or an API error.
fn mailbox(text: &str, what: &str) -> Result<Mailbox, MailError> {
    text.parse()
        .map_err(|e| MailError::Refused(format!("{what} {text:?} is not an address: {e}")))
}

/// The message as lettre builds it: both versions, as `multipart/alternative`; an HTML version that shows the mark
/// goes with it as `multipart/related` (`crate::brand`).
fn build(from: &str, to: &str, r: &Rendered) -> Result<Message, MailError> {
    let mut builder = Message::builder();
    if !r.message_id.is_empty() {
        builder = builder.message_id(Some(r.message_id.clone()));
    }
    builder
        .from(mailbox(from, "the from address")?)
        .to(mailbox(to, "the address")?)
        .subject(r.subject.clone())
        .multipart(body(r)?)
        .map_err(|e| MailError::Refused(e.to_string()))
}

/// The text and the HTML versions; the mark goes with the HTML when the HTML shows it.
fn body(r: &Rendered) -> Result<MultiPart, MailError> {
    let alternative = MultiPart::alternative().singlepart(SinglePart::plain(r.text.clone()));
    if brand::shows_mark(&r.html) {
        Ok(alternative.multipart(brand::with_mark(r.html.clone())?))
    } else {
        Ok(alternative.singlepart(SinglePart::html(r.html.clone())))
    }
}

#[cfg(test)]
#[path = "transports_tests.rs"]
mod tests;
