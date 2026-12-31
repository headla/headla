//! SetupService: the first-run setup. A project with no superuser accepts only
//! the setup request, which names the project and creates the first superuser.
//! Once a superuser exists, setup is closed for good.

use crate::auth::password_check::{check, PasswordFor};
use crate::auth::{hash_password, Origin};
use crate::shared::address::normalize_email;
use crate::shared::context::Context;
use crate::shared::saved::save_permissions;
use headla_core::*;
use headla_db::SetupRepository;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct SetupService {
    ctx: Arc<Context>,
    setup: Arc<dyn SetupRepository>,
    /// Setup is over. Once true it stays true, so the check costs nothing afterwards.
    closed: AtomicBool,
}

crate::opaque_debug!(SetupService);

impl SetupService {
    pub fn new(ctx: Arc<Context>, setup: Arc<dyn SetupRepository>) -> SetupService {
        SetupService {
            ctx,
            setup,
            closed: AtomicBool::new(false),
        }
    }

    /// Whether the project still waits for its first superuser.
    pub async fn needed(&self) -> ApiResult<bool> {
        if self.closed.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let needed = self.setup.needs_setup().await?;
        if !needed {
            self.closed.store(true, Ordering::Relaxed);
        }
        Ok(needed)
    }

    /// Ok once setup is done; until then every request but the setup is refused.
    pub async fn require_done(&self) -> ApiResult<()> {
        if self.needed().await? {
            Err(ApiError::SetupRequired)
        } else {
            Ok(())
        }
    }

    /// Name the project and create its first superuser. `check_breached` is the answer of the setup page
    /// to the leaked-password check: it is stored, and it already applies to this password. Refused
    /// (`SETUP_CLOSED`) once any superuser exists, including when two requests race.
    pub async fn complete(
        &self,
        project_name: &str,
        email: &str,
        password: &str,
        from: Origin,
        check_breached: bool,
    ) -> ApiResult<()> {
        if !self.needed().await? {
            return Err(ApiError::SetupClosed);
        }
        let named = SettingsPatch {
            project_name: Some(project_name.to_string()),
            ..Default::default()
        };
        let name = named.apply(&Settings::default())?.project_name;
        let email = normalize_email(email)?;
        // The first superuser has no second factor yet: the length for an account without one.
        let settings = Settings {
            project_name: name.clone(),
            check_breached_passwords: check_breached,
            ..Settings::default()
        };
        let who = PasswordFor {
            email: &email,
            ..PasswordFor::default()
        };
        check(&self.ctx, &settings, password, &who).await?;
        let user = User {
            id: headla_core::Key::random().to_string(),
            email,
            first_name: String::new(),
            last_name: String::new(),
            password_hash: hash_password(password).await?,
            status: "active".into(),
            ..Default::default()
        };
        let who = Caller {
            user: Some(user.id.clone()),
            ip: from.ip,
            agent: from.user_agent,
            request: from.request,
            ..Caller::system(None)
        };
        let admin = Role::administrator(&crate::access::fresh_role_id());
        let audit = Audit::new(&who, "create", "project", "setup");
        let setup = self.setup.clone();
        let made = save_permissions(&self.ctx, async move {
            setup
                .complete(&name, &user, &admin, check_breached, audit)
                .await
        })
        .await?;
        // Made here or by another request: a superuser exists.
        self.closed.store(true, Ordering::Relaxed);
        made.then_some(()).ok_or(ApiError::SetupClosed)
    }
}

impl SetupService {
    /// Make the built-in Administrator role with the fixed id `id` and no member (the demo content gives it its login).
    pub(crate) async fn administrator_role(&self, id: &str, sys: &Caller) -> ApiResult<()> {
        let audit = Audit::new(sys, "create", "roles", id);
        let (setup, role) = (self.setup.clone(), Role::administrator(id));
        save_permissions(
            &self.ctx,
            async move { setup.administrator(&role, audit).await },
        )
        .await
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
