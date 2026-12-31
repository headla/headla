//! Fake user and session repositories.

use super::person_change::as_checked;
use super::Log;
use async_trait::async_trait;
use headla_core::users::reading::Reading;
use headla_core::*;
use headla_db::{Basis, Checked, PersonChange, Raise, RoleChange, Saved, UserRepository};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

pub(super) fn locked<T>(m: &Mutex<T>) -> ApiResult<std::sync::MutexGuard<'_, T>> {
    m.lock().map_err(|e| ApiError::internal(e.to_string()))
}

/// The role ids each person holds, shared by the fakes that compare them (as one database holds them).
pub type Held = Arc<Mutex<HashMap<String, Vec<String>>>>;

/// The people, shared with the fake sessions.
pub type People = Arc<Mutex<Vec<User>>>;

/// Users with their roles; superusers are counted from `superuser_roles`.
pub struct FakeUsers {
    pub users: People,
    pub roles: Held,
    pub superuser_roles: Mutex<Vec<String>>,
    /// The theme preferences people saved.
    pub preferences: Mutex<HashMap<String, headla_core::users::theme::Preferences>>,
    /// The language and the time zone people chose for the admin.
    pub personal: Mutex<HashMap<String, headla_core::users::personal::Personal>>,
    /// The size of the text and the font people chose.
    pub readings: super::readings::Readings,
    /// When set, every save of a changed person fails before anything is written (as a refused transaction does).
    pub fail_update: std::sync::atomic::AtomicBool,
    /// How many times one person was read by id (`get`), so a test can prove a refused request read nobody.
    pub gets: std::sync::atomic::AtomicUsize,
    /// Whose roles were read (`roles`), so a test can prove that a page reads nobody it does not show.
    pub roles_read: Mutex<Vec<String>>,
    /// How many of the next reads of one person by id work before one fails, as a database error would; None: none fails (#1251).
    pub fail_get: Mutex<Option<usize>>,
    /// What another request does to the person of the next `update_if` or invite sent again, after the service checked them and before they are written.
    pub meanwhile: Mutex<Option<super::person_change::Meanwhile>>,
    log: Log,
    /// Where the links attached to a change are stored (as the database does with the change).
    pub(super) links: Option<Arc<super::FakeOneTime>>,
    /// Where the messages attached to a change are queued once it is committed.
    outbox: Option<Arc<super::FakeOutbox>>,
    /// Holds the next save after it is written until the test lets it go (see [`FakeUsers::pause_after_update`]).
    pub(super) pause: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
    /// The sessions a save that keeps the person's own session moves to the raised version.
    sessions: Option<Arc<super::FakeSessions>>,
}

impl FakeUsers {
    pub fn new(log: Log) -> Self {
        FakeUsers {
            users: People::default(),
            roles: Held::default(),
            preferences: Mutex::default(),
            personal: Mutex::default(),
            readings: Mutex::default(),
            fail_update: Default::default(),
            gets: Default::default(),
            roles_read: Mutex::default(),
            fail_get: Mutex::default(),
            meanwhile: Mutex::default(),
            superuser_roles: Mutex::new(vec!["admin".into()]),
            log,
            links: None,
            outbox: None,
            pause: Mutex::default(),
            sessions: None,
        }
    }
    pub fn add(&self, u: User, roles: &[&str]) {
        if let (Ok(mut us), Ok(mut rs)) = (self.users.lock(), self.roles.lock()) {
            rs.insert(u.id.clone(), roles.iter().map(|r| r.to_string()).collect());
            us.push(u);
        }
    }
    /// Keep the links and messages of the changes this repository sees in `links` and `outbox`.
    pub fn with_attachments(
        mut self,
        links: Arc<super::FakeOneTime>,
        outbox: Arc<super::FakeOutbox>,
    ) -> Self {
        self.links = Some(links);
        self.outbox = Some(outbox);
        self
    }

    /// Move the kept session of a save that raises the version in `sessions` (as the database does in the save's transaction).
    pub fn with_sessions(mut self, sessions: Arc<super::FakeSessions>) -> Self {
        self.roles = sessions.roles.clone();
        self.users = sessions.people.clone();
        self.sessions = Some(sessions);
        self
    }

    fn log(&self, audit: Audit) {
        if let Some(links) = &self.links {
            audit.attach.links.iter().for_each(|l| links.store(l));
        }
        if let Some(outbox) = &self.outbox {
            outbox.committed(&audit);
        }
        if let Ok(mut l) = self.log.lock() {
            l.push(audit);
        }
    }
}

#[async_trait]
impl UserRepository for FakeUsers {
    async fn by_email(&self, email: &str) -> ApiResult<Option<User>> {
        // As the database does: a text value cannot hold a NUL character (issue #1532).
        if email.contains('\0') {
            return Err(ApiError::internal(
                "A value in the query has the wrong type or format.",
            ));
        }
        Ok(locked(&self.users)?
            .iter()
            .find(|u| u.email.eq_ignore_ascii_case(email.trim()))
            .cloned())
    }
    async fn list(&self) -> ApiResult<Vec<User>> {
        Ok(locked(&self.users)?.clone())
    }
    async fn get(&self, id: &str) -> ApiResult<Option<User>> {
        self.gets.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.planned_fault()?;
        Ok(locked(&self.users)?.iter().find(|u| u.id == id).cloned())
    }
    async fn roles(&self, id: &str) -> ApiResult<Vec<String>> {
        locked(&self.roles_read)?.push(id.into());
        Ok(locked(&self.roles)?.get(id).cloned().unwrap_or_default())
    }
    async fn insert(&self, u: &User, roles: &[String], audit: Audit) -> ApiResult<()> {
        if locked(&self.users)?.iter().any(|x| x.email == u.email) {
            return Err(ApiError::not_unique(format!(
                "A user with email {} already exists.",
                u.email
            )));
        }
        locked(&self.roles)?.insert(u.id.clone(), roles.to_vec());
        locked(&self.users)?.push(u.clone());
        self.log(audit);
        Ok(())
    }
    async fn update(
        &self,
        change: &PersonChange<'_>,
        roles: Option<RoleChange<'_>>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Saved> {
        if self.fail_update.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ApiError::internal("the save failed"));
        }
        // As the database does: roles that changed since the check refuse the save.
        if let Some(roles) = roles {
            if self.roles(change.id).await? != roles.checked {
                return Err(roles_changed_meanwhile());
            }
        }
        let roles = roles.and_then(|roles| roles.new);
        let stored = self.get(change.id).await?.ok_or_else(ApiError::forbidden)?;
        let u = super::person_change::after(&stored, change, raise);
        self.keep_an_administrator(&u.id, Some((&u, roles)))?;
        if let Some(slot) = locked(&self.users)?.iter_mut().find(|x| x.id == u.id) {
            *slot = u.clone();
        }
        self.end_links(&stored, &u);
        if let Some(r) = roles {
            locked(&self.roles)?.insert(u.id.clone(), r.to_vec());
        }
        self.log(audit);
        let version = u.token_version;
        let kept = match (raise, &self.sessions) {
            (Raise::EndOthers(id), Some(sessions)) => sessions.carry(&u.id, id, version),
            _ => false,
        };
        let pause = locked(&self.pause)?.take();
        if let Some((saved, go)) = pause {
            saved.notify_one();
            go.notified().await;
        }
        Ok(Saved { version, kept })
    }
    async fn update_if(
        &self,
        change: &PersonChange<'_>,
        basis: Basis<'_>,
        raise: Raise<'_>,
        audit: Audit,
    ) -> ApiResult<Option<Saved>> {
        if !self.still(change.id, basis)? {
            return Ok(None);
        }
        self.update(change, None, raise, audit).await.map(Some)
    }
    async fn delete(&self, id: &str, checked: &Checked, audit: Audit) -> ApiResult<()> {
        as_checked(&self.roles, id, checked)?;
        self.keep_an_administrator(id, None)?;
        locked(&self.users)?.retain(|u| u.id != id);
        self.log(audit);
        Ok(())
    }
    async fn record_login(&self, id: &str, audit: Audit) -> ApiResult<()> {
        if let Some(u) = locked(&self.users)?.iter_mut().find(|x| x.id == id) {
            u.failed_sign_ins = 0;
        }
        self.log(audit);
        Ok(())
    }
    async fn fail_sign_in(&self, id: &str, failures: u32, until: i64, now: i64) -> ApiResult<bool> {
        self.failed(id, failures, until, now)
    }
    async fn renew_password_hash(&self, id: &str, checked: &str, new: &str) -> ApiResult<bool> {
        self.renew(id, checked, new)
    }
    async fn unlock(&self, id: &str, checked: &Checked, audit: Option<Audit>) -> ApiResult<()> {
        as_checked(&self.roles, id, checked)?;
        if let Some(u) = locked(&self.users)?.iter_mut().find(|x| x.id == id) {
            u.failed_sign_ins = 0;
            u.locked_until = 0;
        }
        if let Some(audit) = audit {
            self.log(audit);
        }
        Ok(())
    }
    async fn log_event(&self, audit: Audit) -> ApiResult<()> {
        self.log(audit);
        Ok(())
    }
    async fn send_invite_again(&self, id: &str, c: &Checked, audit: Audit) -> ApiResult<()> {
        as_checked(&self.roles, id, c)?;
        self.still_invited(id)?;
        self.log_event(audit).await
    }
    async fn preferences(&self, id: &str) -> ApiResult<headla_core::users::theme::Preferences> {
        Ok(locked(&self.preferences)?
            .get(id)
            .cloned()
            .unwrap_or_default())
    }
    async fn set_preferences(
        &self,
        id: &str,
        c: &headla_core::users::theme::ThemeChange,
        audit: Audit,
    ) -> ApiResult<()> {
        let saved = c.apply(&self.preferences(id).await?)?;
        locked(&self.preferences)?.insert(id.to_string(), saved);
        self.log(audit);
        Ok(())
    }
    async fn personal(&self, id: &str) -> ApiResult<headla_core::users::personal::Personal> {
        Ok(locked(&self.personal)?.get(id).cloned().unwrap_or_default())
    }
    async fn set_personal(
        &self,
        id: &str,
        c: &headla_core::users::personal::PersonalChange,
        audit: Audit,
    ) -> ApiResult<headla_core::users::personal::Personal> {
        let mut all = locked(&self.personal)?;
        let saved = c.apply(&all.get(id).cloned().unwrap_or_default());
        all.insert(id.to_string(), saved.clone());
        drop(all);
        self.log(audit);
        Ok(saved)
    }
    async fn reading(&self, id: &str) -> ApiResult<Reading> {
        super::readings::get(&self.readings, id)
    }
    async fn set_reading(
        &self,
        id: &str,
        text_size: Option<&str>,
        font: Option<&str>,
        audit: Audit,
    ) -> ApiResult<Reading> {
        super::readings::set(&self.readings, id, text_size, font, || self.log(audit))
    }
}
