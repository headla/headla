//! The device repository: which browsers a person has signed in from, so a sign-in from a new one
//! can be reported to them. The notice is written in the transaction of the device row (the
//! transactional outbox pattern, microservices.io: "The command must atomically update the
//! database and send messages"), so either the device is recorded and the person is told, or
//! neither happened and the next sign-in from that browser is still a new one.

use crate::repositories::jobs::outbox;
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// What a sign-in found out about its device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceSeen {
    /// The person signed in from this device before.
    Known,
    /// A device never seen, and it is the person's first: nothing to report.
    First,
    /// A device never seen, and the person has signed in from others before.
    New,
}

#[async_trait]
pub trait DeviceRepository: Send + Sync {
    /// Note a sign-in from the device with this fingerprint (and user agent). The jobs of
    /// `notice` (the new-sign-in message) are written to the outbox in the same transaction, and
    /// only when the device turns out to be a new one (not the first, not a known one).
    async fn seen(
        &self,
        user_id: &str,
        fingerprint: &str,
        user_agent: &str,
        notice: &Attachments,
    ) -> ApiResult<DeviceSeen>;
}

#[derive(Debug)]
pub struct PgDeviceRepository {
    pub db: Db,
}

#[async_trait]
impl DeviceRepository for PgDeviceRepository {
    async fn seen(
        &self,
        user_id: &str,
        fingerprint: &str,
        user_agent: &str,
        notice: &Attachments,
    ) -> ApiResult<DeviceSeen> {
        let mut tx = self.db.begin().await?;
        let before: i64 =
            sqlx::query_scalar("SELECT count(*) FROM headla_devices WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| db_err(e, true))?;
        let new = sqlx::query(
            "INSERT INTO headla_devices (user_id, fingerprint, user_agent) VALUES ($1, $2, $3)
             ON CONFLICT (user_id, fingerprint) DO NOTHING",
        )
        .bind(user_id)
        .bind(fingerprint)
        .bind(kept_agent(user_agent))
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?
        .rows_affected()
            > 0;
        if !new {
            sqlx::query(
                "UPDATE headla_devices SET last_seen = now() WHERE user_id = $1 AND fingerprint = $2",
            )
            .bind(user_id)
            .bind(fingerprint)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        }
        if new && before > 0 {
            for job in &notice.jobs {
                outbox::insert_job(&mut tx, job).await?;
            }
        }
        tx.commit().await.map_err(|e| db_err(e, true))?;
        Ok(match (new, before) {
            (false, _) => DeviceSeen::Known,
            (true, 0) => DeviceSeen::First,
            (true, _) => DeviceSeen::New,
        })
    }
}
