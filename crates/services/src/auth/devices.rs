//! New-device notices: a sign-in from a browser the person has not used before
//! (a digest of its user agent) is reported to them by email, unless it is their
//! first sign-in ever. Bookkeeping never makes a sign-in fail.

use super::tokens::token_digest;
use super::{AuthService, Origin};
use crate::shared::clock::{mail_moment, now_secs};
use headla_core::*;
use headla_mail::OutgoingMail;

/// The user agent as it may stand in an email: one line, not too long.
fn device_name(user_agent: &str) -> String {
    let line: String = user_agent
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(120)
        .collect();
    line.trim().to_string()
}

impl AuthService {
    /// Note the device of a successful sign-in; tell the person when it is a new one. The notice
    /// is built first and stored with the device row in one transaction, so a process that stops
    /// in between leaves no device without its notice (transactional outbox).
    pub(super) async fn note_device(&self, user: &User, from: &Origin) {
        let Some(agent) = from.user_agent.as_deref().filter(|a| !a.trim().is_empty()) else {
            return;
        };
        let notice = self.new_device_notice(user, from, agent).await;
        let seen = self
            .devices
            .seen(&user.id, &token_digest(agent.trim()), agent, &notice)
            .await;
        if let Err(e) = seen {
            tracing::warn!(error = %e, "could not note the device of a sign-in");
        }
    }

    /// The message that tells of a new browser, as the attachments of a change; empty when there
    /// is no email or the message cannot be built (best effort: a sign-in never fails for it).
    async fn new_device_notice(&self, user: &User, from: &Origin, agent: &str) -> Attachments {
        let built = async {
            if !self.ctx.outbox.ready().await {
                return Ok(Attachments::default());
            }
            let project = self.settings.get().await?.project_name;
            let zone = user.time_zone.as_deref();
            let when = mail_moment(self.settings.as_ref(), zone, now_secs()).await;
            let ip = from.ip.as_deref().unwrap_or("unknown");
            let device = device_name(agent);
            let vars = [
                ("project", project.as_str()),
                ("when", when.as_str()),
                ("device", device.as_str()),
                ("ip", ip),
            ];
            // The carrier of the message; only its attachments are stored, never the entry.
            let mut carrier = Audit::new(&Caller::system(None), "login", "users", &user.id);
            let mail = OutgoingMail::new(&user.email, "new_sign_in", &vars);
            self.ctx.outbox.attach(&mut carrier, mail)?;
            ApiResult::Ok(carrier.attach)
        };
        built.await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "could not build the new-device notice");
            Attachments::default()
        })
    }
}

#[cfg(test)]
#[path = "devices_tests.rs"]
mod devices_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_name_is_one_short_line() {
        assert_eq!(
            device_name("  Mozilla/5.0\r\n(X11)  "),
            "Mozilla/5.0  (X11)"
        );
        assert_eq!(device_name("a\nb"), "a b");
        assert_eq!(device_name(&"x".repeat(500)).len(), 120);
    }
}
