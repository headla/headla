//! The fake two-factor repository: the authenticator codes and the recovery codes, over the fake users.

use super::people::{locked, FakeUsers};
use super::person_change::as_checked;
use async_trait::async_trait;
use headla_core::*;
use headla_db::{Checked, RecoveryCode, TwoFactorRepository};
use std::sync::Mutex;

/// Two-factor state of the fake users: the newest step used and the recovery codes.
#[derive(Default)]
pub struct FakeTwoFactor {
    pub users: Mutex<Vec<(String, Vec<RecoveryCode>)>>,
    pub used: Mutex<Vec<i64>>,
    next: Mutex<i64>,
    /// The fake user repository the secrets and flags live in.
    pub people: Mutex<Option<std::sync::Arc<FakeUsers>>>,
}

impl FakeTwoFactor {
    pub fn on(people: std::sync::Arc<FakeUsers>) -> FakeTwoFactor {
        FakeTwoFactor {
            people: Mutex::new(Some(people)),
            ..Default::default()
        }
    }

    fn with_user<T>(&self, id: &str, f: impl FnOnce(&mut User) -> T) -> ApiResult<Option<T>> {
        let people = locked(&self.people)?.clone();
        let Some(people) = people else {
            return Ok(None);
        };
        let mut users = locked(&people.users)?;
        Ok(users.iter_mut().find(|u| u.id == id).map(f))
    }

    fn put(&self, id: &str, codes: &[String]) -> ApiResult<()> {
        let mut next = locked(&self.next)?;
        let mut all = locked(&self.users)?;
        all.retain(|(u, _)| u != id);
        let list = codes
            .iter()
            .map(|hash| {
                *next += 1;
                RecoveryCode {
                    id: *next,
                    code_hash: hash.clone(),
                }
            })
            .collect();
        all.push((id.to_string(), list));
        Ok(())
    }
}

#[async_trait]
impl TwoFactorRepository for FakeTwoFactor {
    async fn begin(&self, user_id: &str, secret_enc: &str) -> ApiResult<bool> {
        let done = self.with_user(user_id, |u| {
            if u.totp_enabled {
                return false;
            }
            u.totp_secret_enc = Some(secret_enc.into());
            u.totp_last_step = 0;
            true
        })?;
        Ok(done.unwrap_or(false))
    }
    async fn enable(&self, user_id: &str, step: i64, codes: &[String]) -> ApiResult<i64> {
        let version = self.with_user(user_id, |u| {
            u.totp_enabled = true;
            u.totp_last_step = step;
            u.token_version += 1;
            u.token_version
        })?;
        self.put(user_id, codes)?;
        version.ok_or_else(ApiError::forbidden)
    }
    async fn disable(&self, user_id: &str) -> ApiResult<i64> {
        let version = self.with_user(user_id, |u| {
            u.totp_enabled = false;
            u.totp_secret_enc = None;
            u.totp_last_step = 0;
            u.token_version += 1;
            u.token_version
        })?;
        self.put(user_id, &[])?;
        version.ok_or_else(ApiError::forbidden)
    }
    async fn reset(&self, user_id: &str, checked: &Checked) -> ApiResult<()> {
        if let Some(people) = locked(&self.people)?.as_ref() {
            as_checked(&people.roles, user_id, checked)?;
        }
        self.disable(user_id).await.map(|_| ())
    }
    async fn use_step(&self, user_id: &str, step: i64) -> ApiResult<bool> {
        let taken = self.with_user(user_id, |u| {
            if u.totp_last_step < step {
                u.totp_last_step = step;
                true
            } else {
                false
            }
        })?;
        Ok(taken.unwrap_or(false))
    }
    async fn replace_codes(&self, user_id: &str, codes: &[String]) -> ApiResult<()> {
        self.put(user_id, codes)
    }
    async fn unused_codes(&self, user_id: &str) -> ApiResult<Vec<RecoveryCode>> {
        let used = locked(&self.used)?.clone();
        Ok(locked(&self.users)?
            .iter()
            .filter(|(u, _)| u == user_id)
            .flat_map(|(_, codes)| codes.clone())
            .filter(|c| !used.contains(&c.id))
            .collect())
    }
    async fn use_code(&self, id: i64) -> ApiResult<bool> {
        let mut used = locked(&self.used)?;
        if used.contains(&id) {
            return Ok(false);
        }
        used.push(id);
        Ok(true)
    }
}
