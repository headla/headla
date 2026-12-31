//! Forgotten passwords and one-time links (OWASP ASVS V2.5 credential recovery).
//!
//! * `request_reset` answers the same for every address, in the same time: the work
//!   for a known account (a link stored, a message queued) is hidden behind a fixed
//!   minimum duration, and every request counts against the address and the email.
//!   Nothing is sent inside the request; the message is a job of the queue.
//! * `set_password` uses a link up (once, before it expires) and sets the password the
//!   person chose: it checks the password rules first so a mistake does not waste the
//!   link, ends every session of the account, and reports a reset to the person.
//!   An invite link also activates the account. A link works only while the account has
//!   the address the link was sent to (issue #1205), which the save compares again (issue #1294).

use super::passwords::hash_password;
use super::{AuthService, Origin};
use crate::auth::onetime::{link_to, minutes, LINK};
use crate::auth::password_check::{check, two_factor_applies, PasswordFor};
use crate::shared::notice::{attach_notice, Reader};
use crate::shared::saved::save_permissions;
use crate::users::account_of;
use headla_core::*;
use headla_db::{Basis, PersonChange, Purpose, Raise};
use headla_mail::OutgoingMail;
use std::time::{Duration, Instant};

/// A reset request always takes at least this long, known account or not.
pub const RESET_FLOOR: Duration = Duration::from_millis(400);

/// The counters of reset requests and of link attempts (apart from sign-in).
pub(super) const RESET: &str = "reset";

/// The link in an email: the admin's page that sets a password, with the secret.
pub fn set_password_link(public_url: &str, secret: &str) -> String {
    link_to(public_url, "set-password", secret)
}

impl AuthService {
    /// "I forgot my password": if there is an active account for `email`, queue a
    /// message with a reset link. The answer is the same whatever the address.
    pub async fn request_reset(&self, email: &str, from: Origin) -> ApiResult<()> {
        let started = Instant::now();
        let ip = from.ip.clone().unwrap_or_else(|| "unknown".into());
        self.limiter.check_in(RESET, &ip, email).await?;
        self.limiter.failed_in(RESET, &ip, email).await;
        if let Err(e) = self.start_reset(email, &from).await {
            tracing::error!(error = %e, "could not start a password reset");
        }
        tokio::time::sleep(RESET_FLOOR.saturating_sub(started.elapsed())).await;
        Ok(())
    }

    /// The work for a known, active account; nothing for any other address.
    async fn start_reset(&self, email: &str, from: &Origin) -> ApiResult<()> {
        // A NUL character cannot be in an address, and the database cannot hold it in text (issue #1532).
        if email.contains('\0') {
            return Ok(());
        }
        let Some(user) = self
            .users
            .by_email(email)
            .await?
            .filter(|u| u.status == "active")
        else {
            return Ok(());
        };
        self.send_reset_link(&user, from).await
    }

    /// Queue the message with a reset link for `user` (its log entry and the link in one transaction).
    async fn send_reset_link(&self, user: &User, from: &Origin) -> ApiResult<()> {
        if !self.ctx.outbox.ready().await {
            tracing::warn!("a password reset was asked for, but email is not set up");
            return Ok(());
        }
        let who = from.anonymous_caller();
        let mut audit = Audit::new(&who, "password_reset_requested", "users", &user.id);
        audit.user = Some(user.id.clone());
        self.attach_reset_link(user, &mut audit, "reset", &[])
            .await?;
        // The link, the message and the log entry are one transaction.
        self.users.log_event(audit).await
    }

    /// Put a new reset link for `user` and the message `template` that carries it on `audit`, so they are stored
    /// with it in one transaction. `extra`: the variables of the message beyond the project, the link and its minutes.
    /// The account lock uses it for its own message (`lock.rs`).
    pub(super) async fn attach_reset_link(
        &self,
        user: &User,
        audit: &mut Audit,
        template: &str,
        extra: &[(&str, &str)],
    ) -> ApiResult<()> {
        let project = self.settings.get().await?.project_name;
        let secret = self
            .one_time
            .draft(&user.id, (Purpose::Reset, &user.email), audit);
        let link = set_password_link(&self.ctx.public_url, &secret);
        let mins = minutes(Purpose::Reset).to_string();
        let mut vars = vec![
            ("project", project.as_str()),
            ("link", link.as_str()),
            ("minutes", mins.as_str()),
        ];
        vars.extend_from_slice(extra);
        let mail = OutgoingMail::new(&user.email, template, &vars);
        self.ctx.outbox.attach(audit, mail)
    }

    /// Use a link up and set the password: for an invite the account becomes active.
    pub async fn set_password(&self, secret: &str, password: &str, from: Origin) -> ApiResult<()> {
        let ip = from.ip_or_unknown();
        // The rules first, for the person the link is for: a password that is refused does not
        // use the link up.
        let Some(found) = self.person_of_link(secret, &ip).await? else {
            return self.refuse_link(&ip).await;
        };
        let settings = self.settings.get().await?;
        let two_factor = two_factor_applies(&self.ctx, &found).await?;
        check(
            &self.ctx,
            &settings,
            password,
            &PasswordFor::of(&found, two_factor),
        )
        .await?;
        // Hashed before the link is used up: a busy server (issue #1492) must not cost the person their link.
        let hash = hash_password(password).await?;
        let Some((user_id, purpose)) = self.one_time.consume(secret).await? else {
            return self.refuse_link(&ip).await;
        };
        if found.id != user_id {
            return Err(ApiError::invalid_token());
        }
        self.save_password(&found, hash, purpose, &from).await?;
        let who = from.caller_for(&found.id);
        self.password_lifted(&found, &who, "password_reset").await;
        Ok(())
    }

    /// The one answer to a link that sets no password; it counts as a failed try of the address `ip`.
    async fn refuse_link(&self, ip: &str) -> ApiResult<()> {
        self.limiter.failed_in(LINK, ip, ip).await;
        Err(ApiError::invalid_token())
    }

    /// The person the password link `secret` is for, without using it up. None for a link that is not for a password (an email
    /// change), and for one that went to an address the account no longer has: whoever reads the old mailbox may not set a password.
    async fn person_of_link(&self, secret: &str, ip: &str) -> ApiResult<Option<User>> {
        let for_password = |p: Purpose| p != Purpose::EmailChange;
        let linked = self
            .one_time
            .peek_limited((&self.limiter, ip), secret, for_password)
            .await?;
        let Some(link) = linked else {
            return Ok(None);
        };
        let found = account_of(&*self.users, &link.user_id).await?;
        Ok(found.filter(|user| user.email == link.payload))
    }

    /// Store the new password of `user` as `hash`, with the notice of a reset, and end every session, so a stolen one stops working. An
    /// invite makes the account active, and the roles of the person count from then on (issue #1872). Refused as a link that is not known when the account no longer has the address of `user`, to
    /// which the link went: an administrator changed it while the password was checked and hashed (issue #1294).
    async fn save_password(
        &self,
        user: &User,
        hash: String,
        purpose: Purpose,
        from: &Origin,
    ) -> ApiResult<()> {
        let action = match purpose {
            Purpose::Invite => "invite_accepted",
            Purpose::Reset => "password_reset",
            Purpose::EmailChange | Purpose::Fresh | Purpose::Pending => {
                return Err(ApiError::invalid_token())
            }
        };
        let who = from.caller_for(&user.id);
        let mut audit = Audit::new(&who, action, "users", &user.id);
        if purpose == Purpose::Reset {
            self.attach_changed_notice(user, &mut audit).await;
        }
        // Access tokens and sessions made before this are refused from now on: the save raises the token version.
        let (users, person) = (self.users.clone(), user.clone());
        let saved = save_permissions(&self.ctx, async move {
            let change = PersonChange {
                password_hash: Some(&hash),
                accepts_invite: purpose == Purpose::Invite,
                // The link went to this address (`person_of_link`), so whoever used it owns it.
                proven_address: Some(&person.email),
                ..PersonChange::of(&person.id)
            };
            let basis = Basis::Address(&person.email);
            users.update_if(&change, basis, Raise::EndAll, audit).await
        });
        if saved.await?.is_none() {
            return self.refuse_link(&from.ip_or_unknown()).await;
        }
        super::sessions::remove_rows(self.sessions.as_ref(), &user.id, None).await;
        Ok(())
    }

    /// Add the notice that the password changed to the change that is about to be committed, so it
    /// is queued if and only if the change is made (best effort: a notice that can't be built is
    /// logged and the change goes on).
    pub(super) async fn attach_changed_notice(&self, user: &User, audit: &mut Audit) {
        let to = (Reader::of(user), "password_changed");
        let told = attach_notice((self.ctx.as_ref(), self.settings.as_ref()), audit, to, &[]);
        if let Err(e) = told.await {
            tracing::warn!(error = %e, "could not queue the password-changed notice");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_points_to_the_set_password_page_with_the_secret() {
        assert_eq!(
            set_password_link("http://127.0.0.1:8800", "abc"),
            "http://127.0.0.1:8800/admin/set-password#token=abc"
        );
        assert_eq!(
            set_password_link("https://cms.example.com/", "abc"),
            "https://cms.example.com/admin/set-password#token=abc"
        );
    }
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod recovery_tests;

#[cfg(test)]
#[path = "password_link_tests.rs"]
mod password_link_tests;
