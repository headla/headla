//! The mailer: what a worker runs for a `mail.send` job. It opens the sealed
//! variables, renders the template and hands the message to the transport (SMTP
//! with the saved settings, or the log transport in development).

use crate::transports::{LogTransport, MailTransport, SmtpTransport};
use crate::{message_id_header, MailError, SendMail, Templates};
use futures::future::BoxFuture;
use headla_core::net::hosts::OutboundHosts;
use headla_core::transport::{smtp_check, Allowed};
use headla_core::MailSettings;
use headla_core::{Claim, Processed};
use headla_jobs::{JobError, MemoryProcessed, Registry};
use headla_secrets::{Keyring, SecretBox};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Where messages go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Through the SMTP server of the email settings.
    Smtp,
    /// Development: to the log and to this folder (`HEADLA_MAIL=log`).
    Log(PathBuf),
}

/// Reads the saved email settings (the server wires this to the database).
pub type SettingsSource =
    Arc<dyn Fn() -> BoxFuture<'static, Result<MailSettings, String>> + Send + Sync>;

/// The address log-transport mail comes from when none is set.
const LOG_FROM: &str = "Headla <headla@localhost>";

pub struct Mailer {
    mode: Mode,
    templates: Templates,
    /// Opens the job variables.
    jobs_box: SecretBox,
    /// Opens the SMTP password.
    smtp_box: SecretBox,
    settings: SettingsSource,
    /// The messages already sent (idempotent consumer): a job that runs twice sends once.
    processed: Arc<dyn Processed>,
    /// How long a message may stay marked as being sent before its run counts as gone.
    sending_stale: Duration,
    /// What `HEADLA_ALLOW_PLAINTEXT` names.
    plaintext: Allowed,
    /// What `HEADLA_OUTBOUND_HOSTS` names.
    hosts: OutboundHosts,
}

impl std::fmt::Debug for Mailer {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mailer").finish_non_exhaustive()
    }
}

/// The name under which sent messages are recorded.
pub const CONSUMER: &str = "mail.send";

/// How long a message may be marked as being sent before the run that marked it counts as gone.
/// One send is bounded by the SMTP timeouts (20 seconds a step); past this the worker has stopped,
/// and the message may or may not have been delivered.
pub const SENDING_STALE: Duration = Duration::from_secs(60);

impl Mailer {
    /// A mailer for `secret` (the server's), with templates from `templates_dir` if given.
    pub fn new(
        mode: Mode,
        secret: &[u8],
        templates_dir: Option<PathBuf>,
        settings: SettingsSource,
    ) -> Mailer {
        Mailer {
            mode,
            templates: Templates::new(templates_dir),
            jobs_box: SecretBox::new(secret, "mail-jobs"),
            smtp_box: SecretBox::new(secret, "smtp-password"),
            settings,
            processed: Arc::new(MemoryProcessed::default()),
            sending_stale: SENDING_STALE,
            plaintext: Allowed::default(),
            hosts: OutboundHosts::Every,
        }
    }

    /// Seal and open with the keys of `keys` (the current one seals), instead of the one secret
    /// given to [`Mailer::new`]: after a rotation, messages and the SMTP password sealed with a
    /// previous key still open.
    pub fn keyed(mut self, keys: &Keyring) -> Mailer {
        self.jobs_box = SecretBox::with_keys(keys, "mail-jobs");
        self.smtp_box = SecretBox::with_keys(keys, "smtp-password");
        self
    }

    /// The connections the operator allowed to be unencrypted (`HEADLA_ALLOW_PLAINTEXT`): without
    /// the mail server named there, SMTP security `none` to another machine is refused.
    pub fn allow_plaintext(mut self, allowed: Allowed) -> Mailer {
        self.plaintext = allowed;
        self
    }

    /// The hosts that Headla may call (`HEADLA_OUTBOUND_HOSTS`): a mail server that is not one of them gets no message.
    pub fn outbound_hosts(mut self, hosts: OutboundHosts) -> Mailer {
        self.hosts = hosts;
        self
    }

    /// Record sent messages in `processed` (the server's database) instead of in memory, so a
    /// message is sent once even when the job runs again on another instance or after a restart.
    pub fn with_processed(mut self, processed: Arc<dyn Processed>) -> Mailer {
        self.processed = processed;
        self
    }

    /// How long a message may be marked as being sent before the run that marked it counts as
    /// gone (default [`SENDING_STALE`]).
    pub fn sending_stale(mut self, after: Duration) -> Mailer {
        self.sending_stale = after;
        self
    }

    /// Where messages go.
    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// The box that seals the variables of queued messages.
    pub fn jobs_box(&self) -> &SecretBox {
        &self.jobs_box
    }

    /// The box that seals the SMTP password at rest.
    pub fn smtp_box(&self) -> &SecretBox {
        &self.smtp_box
    }

    /// Can mail be sent now: the log transport always, SMTP once there is a server
    /// and a from address.
    pub async fn ready(&self) -> bool {
        match self.mode {
            Mode::Log(_) => true,
            Mode::Smtp => (self.settings)().await.is_ok_and(|s| s.is_ready()),
        }
    }

    /// Deliver one queued message, once. The id is marked as being sent *before* the transport is
    /// called and as sent when the transport has taken the message (idempotent consumer; the id is
    /// also the message's `Message-ID`, so a receiver can drop a copy). A run that finds the message
    /// sent skips it; one that finds it being sent a moment ago waits (a retry); one that finds a
    /// mark that was never finished, a worker that stopped after the send and before the record
    /// (SMTP has no transaction: RFC 5321 section 4.5.4.1 allows a second delivery after a lost
    /// acknowledgement), sends again with the same `Message-ID` and says so in the log.
    pub async fn deliver(&self, job: SendMail) -> Result<(), MailError> {
        let id = job.message_id.clone();
        if id.is_empty() {
            return self.send(job).await;
        }
        match self
            .processed
            .begin(CONSUMER, &id, self.sending_stale)
            .await
        {
            Ok(Claim::Done) => {
                tracing::info!(message = %id, "mail already sent; the repeated job is skipped");
                return Ok(());
            }
            Ok(Claim::InFlight) => {
                return Err(MailError::Unreachable(
                    "this message is being sent by another run of the job; it is looked at again after a wait".into(),
                ));
            }
            Ok(Claim::MaybeDone) => tracing::warn!(
                message = %id,
                "an earlier run of this message stopped before it was recorded as sent: it may have been delivered, and is sent again with the same Message-ID"
            ),
            Ok(Claim::Fresh) => {}
            Err(e) => {
                tracing::warn!(message = %id, error = %e, "could not mark a message as being sent")
            }
        }
        if let Err(e) = self.send(job).await {
            // Not sent: the retry must not wait for a mark that nobody is holding.
            let _ = self.processed.release(CONSUMER, &id).await;
            return Err(e);
        }
        if let Err(e) = self.processed.record(CONSUMER, &id).await {
            tracing::warn!(message = %id, error = %e, "could not record a sent message");
        }
        Ok(())
    }

    /// Open, render and hand one message to the transport.
    async fn send(&self, job: SendMail) -> Result<(), MailError> {
        let mail = job.open(&self.jobs_box)?;
        let mut rendered = self
            .templates
            .render(&mail.template, &mail.lang, &mail.vars)?;
        let settings = (self.settings)().await.map_err(MailError::Unreachable)?;
        let from = if settings.from.is_empty() {
            LOG_FROM
        } else {
            &settings.from
        };
        if !job.message_id.is_empty() {
            rendered.message_id = message_id_header(&job.message_id, from);
        }
        let transport: Box<dyn MailTransport> = match &self.mode {
            Mode::Log(dir) => Box::new(LogTransport::new(dir.clone(), from)),
            Mode::Smtp => {
                if !settings.is_ready() {
                    return Err(MailError::NotConfigured(
                        "set the server and the from address in Settings".into(),
                    ));
                }
                self.hosts
                    .check(&settings.host)
                    .map_err(|no| MailError::Refused(no.to_string()))?;
                // An unencrypted connection to another machine is refused for good (ASVS V12.3.1).
                smtp_check(&settings.host, &settings.security, &self.plaintext)
                    .map_err(MailError::Refused)?;
                let password = settings
                    .password_enc
                    .as_deref()
                    .map(|p| self.smtp_box.open(p))
                    .transpose()?;
                Box::new(SmtpTransport::new(settings, password))
            }
        };
        transport.send(&mail.to, &rendered).await
    }

    /// Add the handler of `mail.send` to `registry`.
    pub fn register(self: &Arc<Self>, registry: Registry) -> Registry {
        let mailer = self.clone();
        registry.on::<SendMail, _, _>(move |mut job, ctx| {
            let mailer = mailer.clone();
            async move {
                if job.message_id.is_empty() {
                    // Queued before messages had ids: the job's own id is just as stable.
                    job.message_id = ctx.id.clone();
                }
                mailer.deliver(job).await.map_err(JobError::from)
            }
        })
    }
}

#[cfg(test)]
#[path = "mailer_tests.rs"]
mod tests;
