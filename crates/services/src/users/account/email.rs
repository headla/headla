//! Changing your email address in two steps (OWASP Authentication Cheat Sheet, "Changing A
//! User's Registered Email Address"):
//!
//! 1. **Request.** The person gives the new address and proves who they are again: the password,
//!    and a code when two-factor sign-in is on. The new address is kept as a *pending* change in
//!    a one-time link (a secret of 244 random bits, only its digest stored, valid 60 minutes, one live
//!    request per person). A confirmation link goes to the **new** address and a notice to the
//!    **old** one, both as jobs of the queue. Nothing about the account has changed yet.
//! 2. **Confirm.** Whoever opens the link from the new address applies the change, once. The old
//!    address gets a last notice. Both steps are in the activity list.
//!
//! Whether the new address belongs to another account is not told at the request (a signed-in
//! person could otherwise find out who has an account); it fails at the confirmation.

use super::AccountService;
use crate::auth::onetime::{link_to, LINK};
use crate::auth::reauth::{Need, Proof};
use crate::auth::Origin;
use crate::shared::address::normalize_email;
use crate::shared::clock::{mail_moment, now_secs};
use crate::shared::crud::CrudService;
use crate::shared::notice::{attach_notice, Reader};
use headla_core::*;
use headla_db::{PersonChange, Purpose, Raise};
use headla_mail::OutgoingMail;
use serde_json::json;

/// The link in an email: the admin's page that confirms the address, with the secret.
pub fn confirm_email_link(public_url: &str, secret: &str) -> String {
    link_to(public_url, "confirm-email", secret)
}

impl AccountService {
    /// Ask to change the signed-in person's email address to `new_email`. Returns the address
    /// the confirmation was sent to (as it is stored).
    pub async fn request_email_change(
        &self,
        acc: &Caller,
        new_email: &str,
        proof: Proof<'_>,
    ) -> ApiResult<String> {
        let new = normalize_email(new_email)?;
        let user = self
            .reauth
            .confirm(acc, proof, Need::PasswordAndCode)
            .await?;
        if new == user.email {
            return Err(ApiError::field(
                "email",
                "That is already your email address.",
            ));
        }
        if !self.ctx.outbox.ready().await {
            return Err(ApiError::conflict(
                "Email is not set up, so the new address cannot be asked to confirm. \
                 Set it up in Settings first.",
            ));
        }
        let mut audit = Audit::new(acc, "email_change_requested", "users", &user.id);
        audit.after = Some(json!({"email": new}));
        let secret = self
            .one_time
            .draft(&user.id, (Purpose::EmailChange, &new), &mut audit);
        // The link, both messages and the log entry are one transaction.
        self.attach_change_mails(Reader::of(&user), (&new, &secret), &mut audit)
            .await?;
        self.users.log_event(audit).await?;
        Ok(new)
    }

    /// Add the two messages of a requested change to `audit`: the confirmation, with the link, to
    /// the new address and a notice to the old one.
    async fn attach_change_mails(
        &self,
        old: Reader<'_>,
        (new, secret): (&str, &str),
        audit: &mut Audit,
    ) -> ApiResult<()> {
        let project = self.settings.get().await?.project_name;
        let link = confirm_email_link(&self.ctx.public_url, secret);
        let minutes = crate::auth::onetime::minutes(Purpose::EmailChange).to_string();
        let when = mail_moment(self.settings.as_ref(), old.time_zone, now_secs()).await;
        let confirm = [
            ("project", project.as_str()),
            ("new_email", new),
            ("link", link.as_str()),
            ("minutes", minutes.as_str()),
        ];
        let notice = [
            ("project", project.as_str()),
            ("new_email", new),
            ("when", when.as_str()),
        ];
        let outbox = &self.ctx.outbox;
        outbox.attach(
            audit,
            OutgoingMail::new(new, "email_change_confirm", &confirm),
        )?;
        outbox.attach(
            audit,
            OutgoingMail::new(old.address, "email_change_notice", &notice),
        )
    }

    /// Use the confirmation link up and apply the pending change. The new address is returned.
    pub async fn confirm_email_change(&self, secret: &str, from: Origin) -> ApiResult<String> {
        let ip = from.ip_or_unknown();
        let email_change = |p: Purpose| p == Purpose::EmailChange;
        let linked = self
            .one_time
            .peek_limited((&self.limiter, &ip), secret, email_change)
            .await?;
        let used = match linked {
            Some(_) => self.one_time.consume_full(secret).await?,
            None => None,
        };
        let Some(link) = used else {
            self.limiter.failed_in(LINK, &ip, &ip).await;
            return Err(ApiError::invalid_token());
        };
        let user = self
            .users
            .get(&link.user_id)
            .await?
            .ok_or_else(ApiError::invalid_token)?;
        let new = link.payload;
        let who = from.caller_for(&user.id);
        let mut audit = Audit::new(&who, "email_changed", "users", &user.id);
        audit.before = Some(json!({"email": user.email}));
        audit.after = Some(json!({"email": new}));
        self.attach_old_address_notice(Reader::of(&user), &new, &mut audit)
            .await;
        let change = PersonChange {
            email: Some(&new),
            // The link went to the new address, so whoever used it owns it.
            proven_address: Some(&new),
            ..PersonChange::of(&user.id)
        };
        self.users.update(&change, None, Raise::No, audit).await?;
        self.written().await;
        Ok(new)
    }

    /// Add the last notice to the old address to the change that is about to be committed, so it
    /// is queued if and only if the change is made (best effort: one that can't be built is
    /// logged and the change goes on).
    async fn attach_old_address_notice(&self, old: Reader<'_>, new: &str, audit: &mut Audit) {
        let vars = [("new_email", new)];
        let told = attach_notice(
            (self.ctx.as_ref(), self.settings.as_ref()),
            audit,
            (old, "email_changed"),
            &vars,
        );
        if let Err(e) = told.await {
            tracing::warn!(error = %e, "could not queue the email-changed notice");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_points_to_the_confirm_page_with_the_secret() {
        assert_eq!(
            confirm_email_link("https://cms.example.com/", "abc"),
            "https://cms.example.com/admin/confirm-email#token=abc"
        );
    }
}
