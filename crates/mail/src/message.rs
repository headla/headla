//! A message on its way: what a service asks for (`OutgoingMail`) and the job the
//! queue stores (`SendMail`), whose variables are sealed because they hold
//! one-time links.

use crate::MailError;
use headla_jobs::Job;
use headla_secrets::SecretBox;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a service asks to be sent: a template, its variables and the recipient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutgoingMail {
    pub to: String,
    pub template: String,
    pub lang: String,
    pub vars: BTreeMap<String, String>,
}

impl OutgoingMail {
    /// A message in English (the language setting picks others once there are translations).
    pub fn new(to: &str, template: &str, vars: &[(&str, &str)]) -> OutgoingMail {
        OutgoingMail {
            to: to.trim().to_string(),
            template: template.into(),
            lang: "en".into(),
            vars: vars
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }
}

/// The queued job. The recipient and the template are readable on the Jobs page;
/// the variables (with the one-time link) are not.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendMail {
    /// The message's own id, stable for as long as the message exists: it names the outbox row
    /// and the job, is recorded when the message is sent (a job that runs twice sends once) and is
    /// the `Message-ID` header. Jobs queued before it existed have none: the job's id stands in.
    #[serde(default)]
    pub message_id: String,
    pub to: String,
    pub template: String,
    pub lang: String,
    pub sealed: String,
}

impl std::fmt::Debug for SendMail {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendMail")
            .field("message_id", &self.message_id)
            .field("to", &self.to)
            .field("template", &self.template)
            .field("lang", &self.lang)
            .field("sealed", &"[redacted]")
            .finish()
    }
}

/// The `Message-ID` header of message `id` sent from `from`: `<id@domain>` with the domain of the
/// from address, unique worldwide as RFC 5322 section 3.6.4 asks.
pub fn message_id_header(id: &str, from: &str) -> String {
    let domain = from
        .rsplit_once('@')
        .map(|(_, d)| d.trim().trim_end_matches('>').trim())
        .filter(|d| {
            !d.is_empty()
                && d.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .unwrap_or("localhost");
    format!("<{id}@{domain}>")
}

impl Job for SendMail {
    const NAME: &'static str = "mail.send";
    /// The server may be down for a while: five runs with growing waits.
    const MAX_ATTEMPTS: u32 = 5;
}

impl SendMail {
    /// The job for `mail` with the message id `message_id`, its variables sealed with `secret`.
    pub fn seal(
        mail: &OutgoingMail,
        secret: &SecretBox,
        message_id: &str,
    ) -> Result<SendMail, MailError> {
        let vars =
            serde_json::to_string(&mail.vars).map_err(|e| MailError::Sealed(e.to_string()))?;
        Ok(SendMail {
            message_id: message_id.into(),
            to: mail.to.clone(),
            template: mail.template.clone(),
            lang: mail.lang.clone(),
            sealed: secret.seal(&vars)?,
        })
    }

    /// The message again.
    pub fn open(&self, secret: &SecretBox) -> Result<OutgoingMail, MailError> {
        let vars: BTreeMap<String, String> = serde_json::from_str(&secret.open(&self.sealed)?)
            .map_err(|e| MailError::Sealed(e.to_string()))?;
        Ok(OutgoingMail {
            to: self.to.clone(),
            template: self.template.clone(),
            lang: self.lang.clone(),
            vars,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_message_hides_its_link_and_opens_to_the_same_message() {
        let secret = SecretBox::new(b"0123456789abcdef0123456789abcdef", "mail-jobs");
        let mail = OutgoingMail::new(
            " ann@example.com ",
            "reset",
            &[
                ("link", "http://x/admin/set-password#token=SECRET123"),
                ("project", "Shop"),
            ],
        );
        let job = SendMail::seal(&mail, &secret, "m1").unwrap_or_else(|e| panic!("{e}"));
        let stored = serde_json::to_string(&job).unwrap_or_default();
        assert!(
            !stored.contains("SECRET123") && !stored.contains("Shop"),
            "{stored}"
        );
        assert!(stored.contains("ann@example.com") && stored.contains("reset"));
        assert_eq!(job.open(&secret), Ok(mail));
        let other = SecretBox::new(b"another secret, long enough!!", "mail-jobs");
        assert!(job.open(&other).is_err());
    }

    #[test]
    fn the_message_id_header_has_the_domain_of_the_from_address() {
        let id = "0b1c";
        assert_eq!(
            message_id_header(id, "team@example.com"),
            "<0b1c@example.com>"
        );
        assert_eq!(
            message_id_header(id, "Team <team@example.com>"),
            "<0b1c@example.com>"
        );
        assert_eq!(
            message_id_header(id, "Headla <headla@localhost>"),
            "<0b1c@localhost>"
        );
        assert_eq!(message_id_header(id, "no address"), "<0b1c@localhost>");
        assert_eq!(
            message_id_header(id, "x@bad domain>\r\nBcc"),
            "<0b1c@localhost>"
        );
    }

    #[test]
    fn a_job_queued_before_message_ids_still_reads() {
        let old = r#"{"to":"a@b.c","template":"reset","lang":"en","sealed":"x"}"#;
        let job: Result<SendMail, _> = serde_json::from_str(old);
        assert_eq!(job.map(|j| j.message_id).ok(), Some(String::new()));
    }

    #[test]
    fn the_job_has_a_stable_name_and_five_runs() {
        assert_eq!((SendMail::NAME, SendMail::MAX_ATTEMPTS), ("mail.send", 5));
    }
}
