//! Fake schema, settings and activity repositories.

use super::{push, Log};
use async_trait::async_trait;
use headla_core::model::recipes::Plan;
use headla_core::*;
use headla_db::*;
use std::sync::Mutex;

/// Schema changes are logged; `syncs` counts policy rebuilds.
pub struct FakeSchema {
    log: Log,
    pub syncs: Mutex<usize>,
    /// The SQL of every plan that was applied.
    pub applied: Mutex<Vec<Vec<String>>>,
    /// What `duplicate_links` answers: (target, the items that link to it).
    pub duplicates: Mutex<Vec<(Key, Vec<Key>)>>,
    /// Every rename that was made.
    pub renames: Mutex<Vec<headla_core::model::rename::Change>>,
    /// The end of the old key's period (unix seconds) of every rename, in the same order as `renames`.
    pub untils: Mutex<Vec<Option<i64>>>,
}

impl FakeSchema {
    pub fn new(log: Log) -> Self {
        FakeSchema {
            log,
            syncs: Mutex::new(0),
            applied: Mutex::default(),
            duplicates: Mutex::default(),
            renames: Mutex::default(),
            untils: Mutex::default(),
        }
    }
}

#[async_trait]
impl SchemaRepository for FakeSchema {
    async fn create_collection(&self, _c: &Collection, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn update_collection(&self, _c: &Collection, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn delete_collection(&self, _name: &str, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn add_field(
        &self,
        _c: &str,
        _f: &Field,
        _fill: Option<&ColumnValue>,
        _s: i32,
        audit: Audit,
    ) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn update_field(&self, _c: &str, _o: &Field, _f: &Field, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn delete_field(&self, _c: &str, _f: &str, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn apply_plan(&self, plan: &Plan, audit: Audit) -> ApiResult<()> {
        if let Ok(mut applied) = self.applied.lock() {
            applied.push(headla_db::plan_sql(plan));
        }
        push(&self.log, audit);
        Ok(())
    }
    async fn duplicate_links(&self, _c: &str, _f: &str) -> ApiResult<Vec<(Key, Vec<Key>)>> {
        Ok(self
            .duplicates
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default())
    }
    async fn order_collections(&self, _c: &[Collection], audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn reorder_fields(&self, _c: &str, _order: &[String], audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn rename(
        &self,
        change: &headla_core::model::rename::Change,
        _after: &Snapshot,
        until: Option<i64>,
        audit: Audit,
    ) -> ApiResult<()> {
        if let Ok(mut untils) = self.untils.lock() {
            untils.push(until);
        }
        if let Ok(mut renames) = self.renames.lock() {
            renames.push(change.clone());
        }
        push(&self.log, audit);
        Ok(())
    }
    async fn add_index(&self, _c: &str, _i: &Index, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn drop_index(&self, _c: &str, _n: &str, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    async fn sync_policies(&self) -> ApiResult<Vec<String>> {
        if let Ok(mut n) = self.syncs.lock() {
            *n += 1;
        }
        Ok(vec![])
    }
}

pub struct FakeSettings {
    log: Log,
    settings: Mutex<Settings>,
    project_id: Mutex<String>,
    /// Every read of the settings fails, as when the database does not answer.
    unreadable: bool,
}

impl FakeSettings {
    pub fn new(log: Log) -> Self {
        FakeSettings {
            log,
            settings: Mutex::new(Settings::default()),
            project_id: Mutex::new(uuid::Uuid::new_v4().to_string()),
            unreadable: false,
        }
    }

    /// Settings whose project default time zone is `zone` (none: the project chose none).
    pub fn zoned(zone: Option<&str>) -> Self {
        FakeSettings {
            settings: Mutex::new(Settings {
                default_time_zone: zone.map(String::from),
                ..Settings::default()
            }),
            ..Self::new(Log::default())
        }
    }

    /// Settings that cannot be read; the zone rules still answer.
    pub fn unreadable() -> Self {
        FakeSettings {
            unreadable: true,
            ..Self::zoned(None)
        }
    }
}

#[async_trait]
impl SettingsRepository for FakeSettings {
    async fn get(&self) -> ApiResult<Settings> {
        if self.unreadable {
            return Err(ApiError::internal("the settings do not answer"));
        }
        self.settings
            .lock()
            .map(|s| s.clone())
            .map_err(|e| ApiError::internal(e.to_string()))
    }
    async fn update(&self, change: SettingsChange<'_>) -> ApiResult<(Settings, bool)> {
        let stored = self.settings.lock();
        let mut stored = stored.map_err(|e| ApiError::internal(e.to_string()))?;
        let Some((new, audit)) = change(&stored)? else {
            return Ok((stored.clone(), false));
        };
        *stored = new.clone();
        push(&self.log, audit);
        Ok((new, true))
    }
    async fn finish_seed(
        &self,
        _g: &[Grant],
        _p: &[RowPolicy],
        _o: &[&str],
        log: &[Audit],
    ) -> ApiResult<()> {
        for audit in log {
            push(&self.log, audit.clone());
        }
        Ok(())
    }
    async fn ping(&self) -> bool {
        true
    }
    async fn project_id(&self) -> ApiResult<String> {
        let id = self.project_id.lock();
        id.map(|id| id.clone())
            .map_err(|e| ApiError::internal(e.to_string()))
    }
    async fn set_project_id(&self, id: &str, audit: Audit) -> ApiResult<()> {
        if let Ok(mut own) = self.project_id.lock() {
            *own = id.to_string();
        }
        push(&self.log, audit);
        Ok(())
    }
    async fn is_demo(&self) -> bool {
        false
    }
    /// The rules of two zones without summer time at the moments the tests use, and of Europe/Berlin in 2026, whose clock goes
    /// forward at 2026-03-29T01:00:00Z and back at 2026-10-25T01:00:00Z; like the database, any other name is an error.
    async fn offset_at(&self, secs: i64, zone: &str) -> ApiResult<Option<i32>> {
        match zone {
            "Europe/Berlin" if (1_774_746_000..1_792_890_000).contains(&secs) => Ok(Some(120)),
            "Europe/Berlin" => Ok(Some(60)),
            "Asia/Yangon" => Ok(Some(390)),
            "America/New_York" => Ok(Some(-300)),
            other => Err(ApiError::internal(format!("no rules for {other}"))),
        }
    }
}

/// Returns whatever entries a test put in (filters are the repository's job).
#[derive(Default)]
pub struct FakeActivity {
    pub entries: Mutex<Vec<Activity>>,
}

#[async_trait]
impl ActivityRepository for FakeActivity {
    async fn list(&self, _q: &ActivityQuery) -> ApiResult<Vec<Activity>> {
        Ok(self.entries.lock().map(|e| e.clone()).unwrap_or_default())
    }

    async fn forget_older_than(&self, _days: u32, _exported_to: Option<i64>) -> ApiResult<u64> {
        Ok(0)
    }
}
