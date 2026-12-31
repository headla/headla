//! In-memory fakes of the provider repositories: linked identities, the settings of the providers and the sign-ins in flight.

use super::{FakeOutbox, Log};
use async_trait::async_trait;
use headla_core::*;
use headla_db::{
    Flow, FlowRepository, Identity, IdentityRepository, ProviderRepository, ProviderRow,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct FakeIdentities {
    rows: Mutex<Vec<Identity>>,
    /// The subjects whose use was recorded, in order.
    pub used: Mutex<Vec<String>>,
    /// Where the messages of a link or an unlink go once the change is stored.
    outbox: Option<Arc<FakeOutbox>>,
    /// The activity entries of stored changes, like the activity log the database keeps with them.
    log: Option<Log>,
}

impl FakeIdentities {
    /// Identities whose changes deliver the messages that go with them to `outbox`.
    pub fn with_outbox(outbox: Arc<FakeOutbox>, log: Log) -> FakeIdentities {
        FakeIdentities {
            rows: Mutex::default(),
            used: Mutex::default(),
            outbox: Some(outbox),
            log: Some(log),
        }
    }

    /// Like the database: the messages of a change go with its activity entry, only when it was stored.
    fn committed(&self, audit: &Audit) {
        if let Some(outbox) = &self.outbox {
            outbox.committed(audit);
        }
        if let Some(log) = &self.log {
            if let Ok(mut log) = log.lock() {
                log.push(audit.clone());
            }
        }
    }
}

#[async_trait]
impl IdentityRepository for FakeIdentities {
    async fn owner(&self, provider: &str, subject: &str) -> ApiResult<Option<String>> {
        let rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        Ok(rows
            .iter()
            .find(|i| i.provider == provider && i.subject == subject)
            .map(|i| i.user_id.clone()))
    }

    async fn of_user(&self, user_id: &str) -> ApiResult<Vec<Identity>> {
        let rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        Ok(rows
            .iter()
            .filter(|i| i.user_id == user_id)
            .cloned()
            .collect())
    }

    async fn add(
        &self,
        (user_id, provider, subject): (&str, &str, &str),
        email: &str,
        stored: Audit,
    ) -> ApiResult<()> {
        let mut rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        if rows
            .iter()
            .any(|i| i.provider == provider && i.subject == subject)
        {
            return Err(ApiError::not_unique("already linked"));
        }
        let id = rows.len() as i64 + 1;
        rows.push(Identity {
            id,
            user_id: user_id.into(),
            provider: provider.into(),
            subject: subject.into(),
            email: email.into(),
            created: String::new(),
        });
        self.committed(&stored);
        Ok(())
    }

    async fn used(&self, _: &str, subject: &str) -> ApiResult<()> {
        let mut used = self.used.lock().map_err(|_| ApiError::internal("lock"))?;
        used.push(subject.into());
        Ok(())
    }

    async fn remove(&self, user_id: &str, id: i64, audit: Audit) -> ApiResult<bool> {
        let mut rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        let before = rows.len();
        rows.retain(|i| !(i.id == id && i.user_id == user_id));
        let removed = rows.len() < before;
        if removed {
            self.committed(&audit);
        }
        Ok(removed)
    }
}

#[derive(Default)]
pub struct FakeProviders {
    rows: Mutex<Vec<ProviderRow>>,
}

#[async_trait]
impl ProviderRepository for FakeProviders {
    async fn get(&self, id: &str) -> ApiResult<Option<ProviderRow>> {
        let rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        Ok(rows.iter().find(|r| r.id == id).cloned())
    }

    async fn all(&self) -> ApiResult<Vec<ProviderRow>> {
        let rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        Ok(rows.clone())
    }

    async fn save(&self, row: &ProviderRow, _: Audit) -> ApiResult<()> {
        let mut rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        rows.retain(|r| r.id != row.id);
        rows.push(row.clone());
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeFlows {
    rows: Mutex<Vec<(String, Flow)>>,
}

#[async_trait]
impl FlowRepository for FakeFlows {
    async fn create(&self, state_hash: &str, flow: &Flow, _: u64) -> ApiResult<()> {
        let mut rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        rows.push((state_hash.into(), flow.clone()));
        Ok(())
    }

    async fn take(&self, state_hash: &str) -> ApiResult<Option<Flow>> {
        let mut rows = self.rows.lock().map_err(|_| ApiError::internal("lock"))?;
        let at = rows.iter().position(|(h, _)| h == state_hash);
        Ok(at.map(|i| rows.remove(i).1))
    }
}
