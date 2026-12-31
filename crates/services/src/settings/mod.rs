//! SettingsService: every project setting through one row. The public settings
//! (name, language, sign-in picture) can be read by anyone; the others need a
//! `select` grant on `headla:settings`, and a grant's column list narrows both
//! reading and changing. Also service health.

use crate::shared::administrator::require_administrator;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::{allowed_columns, Access};
use headla_core::items::told;
use headla_core::*;
use headla_db::{Repositories, SettingsRepository};
use headla_mail::OutgoingMail;
use headla_secrets::SecretBox;
use serde_json::{Map, Value};
use std::sync::Arc;

/// Whether PostgreSQL and Redis answer.
#[derive(Debug)]
pub struct Health {
    pub postgres: bool,
    pub redis: bool,
}

/// The settings with the names of the fields the caller may see.
pub type Visible = (Settings, Vec<&'static str>);

pub struct SettingsService {
    ctx: Arc<Context>,
    settings: Arc<dyn SettingsRepository>,
    /// Seals the SMTP password at rest.
    smtp_box: SecretBox,
    /// What is wrong with where the server secret is kept; the server finds it when it starts.
    secret_warning: Option<String>,
}

crate::opaque_debug!(SettingsService);

impl CrudService for SettingsService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The fields `acc` may read: the public ones always; the private ones with a
/// `select` grant on `headla:settings`, limited to its columns.
fn readable(a: &Access, acc: &Caller) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = PUBLIC_FIELDS.to_vec();
    if a.can(acc, "headla:settings", "select") {
        let cols = allowed_columns(a, acc, "headla:settings", "select");
        out.extend(
            PRIVATE_FIELDS
                .iter()
                .filter(|f| cols.as_ref().is_none_or(|c| c.iter().any(|x| x == **f))),
        );
    }
    out
}

/// The fields whose value differs, before and after, as two JSON objects. The
/// SMTP password is never written down: only that it was set, changed or removed.
fn changed(old: &Settings, new: &Settings) -> (Value, Value) {
    let (a, b) = (old.to_json(&FIELDS), new.to_json(&FIELDS));
    let (mut before, mut after) = (Map::new(), Map::new());
    for f in FIELDS {
        if a[f] != b[f] {
            before.insert(f.into(), a[f].clone());
            after.insert(f.into(), b[f].clone());
        }
    }
    if old.mail.password_enc != new.mail.password_enc {
        let word = |set: bool| if set { "set" } else { "not set" };
        before.insert(
            "smtp_password".into(),
            word(old.mail.password_enc.is_some()).into(),
        );
        after.insert(
            "smtp_password".into(),
            word(new.mail.password_enc.is_some()).into(),
        );
    }
    (Value::Object(before), Value::Object(after))
}

/// The settings service, wired to its repository; the SMTP password is sealed with a key of its own.
pub(crate) fn build(
    ctx: &Arc<Context>,
    repos: &Repositories,
    keys: &headla_secrets::Keyring,
) -> SettingsService {
    let smtp_box = SecretBox::with_keys(keys, "smtp-password");
    SettingsService::new(ctx.clone(), repos.settings.clone(), smtp_box)
}

impl SettingsService {
    pub fn new(
        ctx: Arc<Context>,
        settings: Arc<dyn SettingsRepository>,
        smtp_box: SecretBox,
    ) -> SettingsService {
        SettingsService {
            ctx,
            settings,
            smtp_box,
            secret_warning: None,
        }
    }

    /// The service of a server whose secret is kept in a place that `warning` is about.
    pub(crate) fn warning_of_the_secret(self, warning: Option<String>) -> SettingsService {
        SettingsService {
            secret_warning: warning,
            ..self
        }
    }

    /// Refuse a caller who may not read every project setting.
    pub async fn require_all(&self, acc: &Caller) -> ApiResult<()> {
        let access = self.access().await?;
        access.require_whole(acc, "headla:settings", "select")
    }

    /// May `acc` know what runs the server? Only a signed-in caller who may read every setting (OWASP ASVS 5.0.0 V13.4): a grant
    /// for everybody is not enough, nor is a sign-in whose two-factor setup is not done. An error says
    /// that the rights could not be read (issue #1449).
    pub async fn may_know_the_server(&self, acc: &Caller) -> ApiResult<bool> {
        if acc.kind() == CallerKind::Anonymous || acc.two_factor_pending {
            return Ok(false);
        }
        let access = self.access().await?;
        let whole = access.require_whole(acc, "headla:settings", "select");
        Ok(whole.is_ok())
    }

    /// What `acc` is told about where the server secret is kept (issue #1503): nothing to a caller who may not know the server.
    /// When the rights cannot be read the warning is left out and the log says why: the settings beside it may just have been saved.
    pub async fn secret_warning(&self, acc: &Caller) -> Option<String> {
        let warning = self.secret_warning.as_ref()?;
        let told = self.may_know_the_server(acc).await.unwrap_or_else(|e| {
            tracing::error!(error = %e, "could not read who may see the warning about the server secret");
            false
        });
        told.then(|| warning.clone())
    }

    /// Public: the project's name.
    pub async fn project_name(&self) -> ApiResult<String> {
        Ok(self.settings.get().await?.project_name)
    }

    /// Public: is this a demo project (made by `--demo`)? The admin says so in a banner.
    pub async fn is_demo(&self) -> bool {
        self.settings.is_demo().await
    }

    pub async fn health(&self) -> Health {
        Health {
            postgres: self.settings.ping().await,
            redis: self.ctx.cache.is_up().await,
        }
    }

    /// The settings the caller may see (never an error for the public ones).
    pub async fn get(&self, acc: &Caller) -> ApiResult<Visible> {
        let a = self.access().await?;
        Ok((self.settings.get().await?, readable(&a, acc)))
    }

    /// Change settings (needs `update` on `headla:settings`, and on each column
    /// the grant limits it to, and an administrator for what a sign-in can be taken over with, `CHANGERS`). Returns the new settings, as `get` would.
    pub async fn update(&self, patch: &SettingsPatch, acc: &Caller) -> ApiResult<Visible> {
        let a = self.access().await?;
        a.require_fields(acc, ("headla:settings", "update"), &patch.fields())?;
        let (now, changed) = self
            .settings
            .update(&|current| self.changed_by(patch, current, acc))
            .await?;
        if changed {
            self.written().await;
        }
        Ok((now, readable(&a, acc)))
    }

    /// What `patch` of `acc` makes of the stored settings `current`, with its activity entry (None when it changes nothing), or why it
    /// is refused. All of it is decided on what is stored when the save writes, never on an older read (issue #1889).
    fn changed_by(
        &self,
        patch: &SettingsPatch,
        current: &Settings,
        acc: &Caller,
    ) -> ApiResult<Option<(Settings, Audit)>> {
        if let Some(field) = patch.for_administrators(current) {
            require_administrator(acc, &format!("the setting \"{}\"", told(field)))?;
        }
        let mut new = patch.apply(current)?;
        if let Some(Some(password)) = &patch.mail.password {
            new.mail.password_enc = Some(self.seal_password(password)?);
        }
        // Only a new server is checked, so a host that was taken from the list does not hold up the other settings.
        if new.mail.host != current.mail.host && !new.mail.host.is_empty() {
            let hosts = &self.ctx.hosts;
            hosts
                .check(&new.mail.host)
                .map_err(|no| ApiError::field("smtp_host", no.to_string()))?;
        }
        if new == *current {
            return Ok(None);
        }
        let (before, after) = changed(current, &new);
        let mut audit = Audit::new(acc, "update", "settings", "project");
        audit.before = Some(before);
        audit.after = Some(after);
        Ok(Some((new, audit)))
    }
}

impl SettingsService {
    /// The password as it is stored: sealed with a key from the server secret.
    fn seal_password(&self, password: &str) -> ApiResult<String> {
        if password.chars().count() > MAX_MAIL_PASSWORD_LEN {
            return Err(ApiError::field(
                "smtp_password",
                format!("At most {MAX_MAIL_PASSWORD_LEN} characters."),
            ));
        }
        self.smtp_box
            .seal(password)
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    /// Queue a test email to `to` (needs `update` on every email setting of
    /// `headla:settings`, since it uses them all). It is sent by a worker like any
    /// message; if it fails, the Jobs page shows why.
    pub async fn send_test(&self, to: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.access().await?;
        a.require_fields(acc, ("headla:settings", "update"), &MAIL_FIELDS)?;
        let to = crate::shared::address::normalize_email(to)?;
        if !self.ctx.outbox.ready().await {
            return Err(ApiError::conflict(
                "Email is not set up: save the server and the from address first.",
            ));
        }
        let project = self.settings.get().await?.project_name;
        let mail = OutgoingMail::new(&to, "test", &[("project", project.as_str())]);
        self.ctx.outbox.queue(mail).await
    }
}

/// Where the mailer reads the saved email settings: the settings row, read each time a message is sent (the server and the
/// test kit both build the mailer with it).
pub fn mail_settings_source(settings: Arc<dyn SettingsRepository>) -> headla_mail::SettingsSource {
    Arc::new(move || {
        let settings = settings.clone();
        Box::pin(async move {
            settings
                .get()
                .await
                .map(|s| s.mail)
                .map_err(|e| e.to_string())
        })
    })
}

#[cfg(test)]
mod administrator_tests;
#[cfg(test)]
mod mail_tests;
#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
