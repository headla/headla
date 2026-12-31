//! Headla's email: templates with plain-text and HTML defaults that can be
//! overridden by files, a sealed message that travels through the job queue,
//! and two ways out: SMTP (lettre with rustls, no OpenSSL) and a log transport for
//! development that writes each message to the log and to a folder.
//!
//! Nothing here runs inside an API request. A service builds an [`OutgoingMail`],
//! the queue stores it as a [`SendMail`] job (its variables sealed with a key from
//! the server secret, since they hold one-time links), and a worker delivers it,
//! with the retries of the job queue.

mod address;
mod brand;
mod error;
mod mailer;
mod message;
mod outbox;
pub mod templates;
pub mod transports;

pub use address::{normalize as normalize_email, MAX_ADDRESS_LEN, MAX_LOCAL_LEN};
pub use error::MailError;
pub use mailer::{Mailer, Mode, SettingsSource, CONSUMER};
pub use message::{message_id_header, OutgoingMail, SendMail};
pub use outbox::{JobOutbox, LinkGuard, Outbox};
pub use templates::{Rendered, Templates};
pub use transports::{send_log, send_smtp, LogTransport, MailTransport, SmtpTransport};

#[cfg(test)]
mod debug_tests;
