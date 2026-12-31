//! UserService for the signed-in user: who they are and which admin areas they may manage.

use crate::auth::password_check::{self, PasswordFor};
use crate::shared::crud::CrudService;
use crate::users::{UserService, UserWithRoles};
use headla_core::*;

/// The signed-in user, with what the admin should show them.
#[derive(Debug)]
pub struct Me {
    pub user: UserWithRoles,
    pub superuser: bool,
    /// (area, allowed): each system resource and whether its page may be opened (`Abilities::areas`).
    pub can_manage: Vec<(&'static str, bool)>,
    /// Whether email can be sent now (so the admin offers invites).
    pub mail_ready: bool,
    /// Two-factor sign-in is on for this person.
    pub two_factor: bool,
    /// A role of theirs requires two-factor sign-in.
    pub two_factor_required: bool,
    /// It is required and not set up yet: only the setup is allowed until it is.
    pub two_factor_setup_required: bool,
    /// They may open a browser session of the admin (`headla_access::panel_allowed`).
    pub admin_access: bool,
    /// The shortest password this person may choose now (15 or more without two-factor sign-in,
    /// 12 with it or when a role requires it).
    pub password_min_length: usize,
    /// The theme they chose and their custom theme.
    pub preferences: headla_core::users::theme::Preferences,
    /// The language they chose for the admin (none: the language of the browser).
    pub language: Option<String>,
    /// The size of the text and the font they chose.
    pub reading: headla_core::users::reading::Reading,
    /// The time zone they chose (none: the project's default, else the browser's).
    pub time_zone: Option<String>,
}

impl UserService {
    /// What the signed-in caller may do, by collection and system resource: the list the admin hides pages and buttons by.
    /// It is made by the decision every check of the server makes, and is no check itself.
    pub async fn abilities(&self, acc: &Caller) -> ApiResult<headla_access::Abilities> {
        acc.user.as_ref().ok_or_else(ApiError::forbidden)?;
        Ok(self.access().await?.abilities(acc))
    }

    pub async fn me(&self, acc: &Caller) -> ApiResult<Me> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        let user = self.find(&id).await?;
        let a = self.access().await?;
        // The areas of the admin, from the same list `GET /users/me/abilities` gives and the privilege their pages need (issue #544).
        let can_manage = a.abilities(acc).areas();
        let required = a.requires_two_factor(&acc.roles);
        let who = PasswordFor::of(&user.user, user.user.totp_enabled || required);
        let password_min_length = password_check::required(&self.settings_now().await?, &who);
        let personal = self.users.personal(&id).await?;
        Ok(Me {
            password_min_length,
            preferences: self.users.preferences(&id).await?,
            reading: self.users.reading(&id).await?,
            language: personal.language,
            time_zone: personal.time_zone,
            two_factor: user.user.totp_enabled,
            two_factor_required: required,
            two_factor_setup_required: acc.two_factor_pending,
            admin_access: headla_access::panel_allowed(&a, &a.roles_of(&id)),
            user,
            superuser: acc.superuser,
            can_manage,
            mail_ready: self.ctx().outbox.ready().await,
        })
    }
}
