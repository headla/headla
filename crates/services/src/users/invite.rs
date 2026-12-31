//! Inviting people by email: an administrator gives an address and roles, never a
//! password. The person gets a one-time link (60 minutes) to choose their own, and
//! their account is "invited" (it cannot sign in) until they do.

use super::person::checked_names;
use super::{check_account, check_roles, check_sign_in, person, UserService};
use crate::auth::onetime::minutes;
use crate::auth::{hash_password, set_password_link};
use crate::shared::address::normalize_email;
use crate::shared::crud::CrudService;
use headla_core::*;
use headla_db::Purpose;
use headla_mail::OutgoingMail;

/// Someone to invite.
#[derive(Debug)]
pub struct Invite {
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub roles: Vec<String>,
}

/// The 409 when there is no way to send the email.
fn no_mail() -> ApiError {
    ApiError::conflict(
        "Email is not set up, so no invite can be sent. Set it up in Settings, or give the person a password.",
    )
}

impl UserService {
    /// Make an invited account and queue the email with the link. Needs `insert`
    /// on `headla:users`, and on each field that is sent. Returns the new user's id.
    pub async fn invite(&self, new: Invite, acc: &Caller) -> ApiResult<String> {
        let a = self.access().await?;
        a.require_fields(acc, ("headla:users", "insert"), &new.fields())?;
        let email = normalize_email(&new.email)?;
        let names = checked_names(&new.first_name, &new.last_name)?;
        let roles = check_roles(&a, acc, &[], &new.roles)?;
        if !self.ctx.outbox.ready().await {
            return Err(no_mail());
        }
        // Nobody knows this password: the person chooses theirs from the link.
        let unknown = hash_password(&random_token()).await?;
        let user = person(email, names, unknown, "invited");
        // The user, the link and the message are one transaction: an invited person always has
        // a link, and a message is only queued for a person that exists.
        let mut audit =
            super::membership::joined(Audit::new(acc, "invite", "users", &user.id), &roles);
        self.invite_message(&user, &mut audit).await?;
        self.store_new(user, &roles, audit, acc).await
    }

    /// Send a new invite link to someone who has not accepted yet (the old link
    /// stops working). Needs `update` on `headla:users` without a column list and the right to every role of the person.
    pub async fn resend_invite(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.access().await?;
        a.require_whole(acc, "headla:users", "update")?;
        let user = self.users.get(id).await?.ok_or_else(ApiError::forbidden)?;
        let roles = self.users.roles(id).await?;
        let checked = check_account(&a, acc, (id, &roles))?;
        check_sign_in(&a, acc, &roles)?;
        if user.status != "invited" {
            return Err(ApiError::conflict(INVITE_ACCEPTED));
        }
        if !self.ctx.outbox.ready().await {
            return Err(no_mail());
        }
        let mut audit = Audit::new(acc, "invite", "users", &user.id);
        self.invite_message(&user, &mut audit).await?;
        // They may accept the first invite from here on, so the write compares the status once more.
        self.users.send_invite_again(id, &checked, audit).await
    }

    /// Add a link for `user` and the message that carries it to `audit`, so both are stored
    /// together with the change it describes.
    async fn invite_message(&self, user: &User, audit: &mut Audit) -> ApiResult<()> {
        let secret = self
            .one_time
            .draft(&user.id, (Purpose::Invite, &user.email), audit);
        let project = self.settings.get().await?.project_name;
        let link = set_password_link(&self.ctx.public_url, &secret);
        let name = if user.first_name.is_empty() {
            "there"
        } else {
            &user.first_name
        };
        let mins = minutes(Purpose::Invite).to_string();
        let vars = [
            ("project", project.as_str()),
            ("name", name),
            ("link", link.as_str()),
            ("minutes", mins.as_str()),
        ];
        let mail = OutgoingMail::new(&user.email, "invite", &vars);
        self.ctx.outbox.attach(audit, mail)
    }
}
