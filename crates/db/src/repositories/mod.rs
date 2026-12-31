//! One repository per resource, grouped by domain (the folders of `ARCHITECTURE.md`): a trait (so services
//! can be tested with fakes) and its PostgreSQL implementation. `Repositories` holds every repository as a trait
//! object, in the order of the domains.

mod access;
mod activity;
pub(crate) mod auth;
mod automations;
pub mod items;
pub(crate) mod jobs;
pub(crate) mod model;
mod settings;
mod shared;
mod users;

pub use access::{PgRoleRepository, PolicyDelete, RoleRepository};
pub use activity::{
    ActivityRepository, Batch, Entry, ExportBatch, ExportRepository, PgActivityRepository,
    PgExport, SecurityBatchOps, SecurityEvent,
};
pub use auth::{
    ApiTokenRepository, Attempt, Consumed, DeviceRepository, DeviceSeen, Holder, NewSession,
    OneTimeRepository, PgApiTokenRepository, PgDeviceRepository, PgOneTimeRepository,
    PgSessionRepository, PgSetupRepository, PgTwoFactorRepository, Purpose, Race, RecoveryCode,
    Renew, Renewed, Rotated, SessionRepository, SetupRepository, Spent, TwoFactorRepository,
};
pub use auth::{
    Flow, FlowRepository, Identity, IdentityRepository, PgFlowRepository, PgIdentityRepository,
    PgProviderRepository, ProviderRepository, ProviderRow,
};
pub use automations::{PgWebhookRepository, StoredWebhook, WebhookRepository};
pub use items::revisions::{PgRevisionRepository, Plan, RevisionRepository};
pub use items::{Found, ItemRepository, Page, PgItemRepository, Reader};
pub use jobs::{JobRepository, PgJobRepository, PgOutbox, PgProcessed};
pub use model::{
    create_index_sql, plan_sql, PgSchemaRepository, PgSnapshotRepository, SchemaRepository,
    SnapshotRepository,
};
pub use settings::{PgSettingsRepository, SettingsChange, SettingsRepository};
pub use shared::{rotate_sealed, Reseal, Resealed, Sealed};
pub use users::{
    Basis, Checked, PersonChange, PgUserRepository, Raise, Raised, RoleChange, Saved,
    UserRepository,
};

use crate::Db;
use headla_core::queue_name;
use headla_core::{OutboxStore, Processed};
use std::sync::Arc;

/// Every repository, as trait objects.
#[derive(Clone)]
pub struct Repositories {
    // auth
    pub sessions: Arc<dyn SessionRepository>,
    pub api_tokens: Arc<dyn ApiTokenRepository>,
    pub devices: Arc<dyn DeviceRepository>,
    pub one_time: Arc<dyn OneTimeRepository>,
    pub identities: Arc<dyn IdentityRepository>,
    pub providers: Arc<dyn ProviderRepository>,
    pub flows: Arc<dyn FlowRepository>,
    pub two_factor: Arc<dyn TwoFactorRepository>,
    pub setup: Arc<dyn SetupRepository>,
    // users
    pub users: Arc<dyn UserRepository>,
    // access
    pub roles: Arc<dyn RoleRepository>,
    // model
    pub snapshots: Arc<dyn SnapshotRepository>,
    pub schema: Arc<dyn SchemaRepository>,
    // items
    pub items: Arc<dyn ItemRepository>,
    /// Revisions, drafts and scheduled changes of items.
    pub revisions: Arc<dyn RevisionRepository>,
    // settings
    pub settings: Arc<dyn SettingsRepository>,
    // activity
    pub activity: Arc<dyn ActivityRepository>,
    // jobs
    pub jobs: Arc<dyn JobRepository>,
    // webhooks
    pub webhooks: Arc<dyn WebhookRepository>,
    /// Jobs and events written with the change that causes them, and their relay to the queue.
    pub outbox: Arc<dyn OutboxStore>,
    /// The messages handled by idempotent consumers (a job that runs twice has its effect once).
    pub processed: Arc<dyn Processed>,
}

impl std::fmt::Debug for Repositories {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Repositories").finish_non_exhaustive()
    }
}

impl Repositories {
    /// The PostgreSQL repositories on one pool.
    pub fn postgres(db: &Db) -> Repositories {
        let db = || db.clone();
        let queue = queue_name(db().pg_schema.as_deref());
        Repositories {
            sessions: Arc::new(PgSessionRepository { db: db() }),
            api_tokens: Arc::new(PgApiTokenRepository { db: db() }),
            devices: Arc::new(PgDeviceRepository { db: db() }),
            one_time: Arc::new(PgOneTimeRepository { db: db() }),
            identities: Arc::new(PgIdentityRepository { db: db() }),
            providers: Arc::new(PgProviderRepository { db: db() }),
            flows: Arc::new(PgFlowRepository { db: db() }),
            two_factor: Arc::new(PgTwoFactorRepository { db: db() }),
            setup: Arc::new(PgSetupRepository { db: db() }),
            users: Arc::new(PgUserRepository { db: db() }),
            roles: Arc::new(PgRoleRepository { db: db() }),
            snapshots: Arc::new(PgSnapshotRepository { db: db() }),
            schema: Arc::new(PgSchemaRepository { db: db() }),
            items: Arc::new(PgItemRepository { db: db() }),
            revisions: Arc::new(PgRevisionRepository { db: db() }),
            settings: Arc::new(PgSettingsRepository { db: db() }),
            activity: Arc::new(PgActivityRepository { db: db() }),
            jobs: Arc::new(PgJobRepository {
                queue: queue.clone(),
                db: db(),
            }),
            webhooks: Arc::new(PgWebhookRepository { db: db() }),
            outbox: Arc::new(PgOutbox { queue, db: db() }),
            processed: Arc::new(PgProcessed { db: db() }),
        }
    }
}
