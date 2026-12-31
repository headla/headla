//! The sweep of bytes no file holds (issue #288). `DELETE /files/{id}` forgets the bytes of a file with its item, but an item removed another way
//! (a cascade, SQL) leaves them under a key nothing refers to. The nightly job `files.sweep` lists the keys of the driver, keeps
//! those an item of `files` names and forgets the others with their copies, once they are older than the grace period, so the bytes of an upload
//! that is being stored are never swept. A place that holds the files of another project is left as it is (`owner`, issue #1863).

use super::storage::Kept;
use super::{FileService, COLLECTION};
use crate::shared::crud::CrudService;
use headla_core::*;
use headla_jobs::{Job, JobError, Registry, Schedule};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// How old bytes must be before the sweep may forget them: an hour, so an upload that is being stored is never swept.
pub const GRACE: Duration = Duration::from_secs(60 * 60);

/// How many keys are looked up in one query.
const BATCH: usize = 100;

/// The job that forgets the bytes no file holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SweepFiles;

impl Job for SweepFiles {
    const NAME: &'static str = "files.sweep";
    const MAX_ATTEMPTS: u32 = 3;
}

/// The sweep runs every night at 04:30 UTC, with the other clean-ups.
pub fn schedule() -> Option<Schedule> {
    Schedule::new(SweepFiles::NAME, "30 4 * * *", || SweepFiles).ok()
}

/// The registry with the handler of `files.sweep`.
pub fn register(services: &Arc<crate::Services>, own: Registry) -> Registry {
    let services = services.clone();
    own.on::<SweepFiles, _, _>(move |_, _| {
        let services = services.clone();
        async move {
            let n = services.files.sweep(GRACE).await.map_err(|e| match e {
                // The marker does not come back by itself.
                ApiError::Conflict(_) => JobError::fatal(e),
                e => JobError::retry(e),
            })?;
            tracing::info!(forgotten = n, "bytes no file holds forgotten");
            Ok(())
        }
    })
}

/// The file `key` belongs to: a copy counts for its file. Only a key the database made (a UUID, as it writes one) is a file's, so anything
/// else in the store is left alone.
fn file_of(key: &str) -> Option<Uuid> {
    let base = key.split('.').next()?;
    let file = Uuid::try_parse(base).ok()?;
    (file.to_string() == base).then_some(file)
}

impl FileService {
    /// Forget the bytes (and copies) of every key no item of `files` names and that is older than `grace`. Returns how many files were forgotten.
    /// A project without the collection forgets nothing, since it cannot tell which bytes are held. It is an error, and nothing more is
    /// forgotten, when the marker beside the files is gone or names another project; it is read again for each batch. A file that the store
    /// cannot forget is named in the log, and the others are still forgotten: the error comes at the end (issue #1985).
    pub async fn sweep(&self, grace: Duration) -> ApiResult<usize> {
        if self.access().await?.collection(COLLECTION).is_none() {
            return Ok(0);
        }
        let owner = self.owner();
        owner.check().await?;
        let kept = self.files_kept().await?.into_iter();
        let mut old = kept.filter(|(_, age)| *age >= grace.as_secs());
        let (mut forgotten, mut failed) = (0, 0);
        loop {
            let batch: Vec<String> = old
                .by_ref()
                .take(BATCH)
                .map(|(file, _)| file.to_string())
                .collect();
            if batch.is_empty() {
                break;
            }
            let held = self.held(&batch).await?;
            owner.check().await?;
            for key in batch.iter().filter(|k| !held.contains(*k)) {
                let Err(error) = self.storage.forget(key).await else {
                    forgotten += 1;
                    continue;
                };
                tracing::error!(key, %error, "the bytes no file holds could not be forgotten");
                failed += 1;
                // A store that is gone fails here too, so it is not asked for every other file.
                owner.check().await?;
            }
        }
        if failed > 0 {
            return Err(ApiError::internal(format!(
                "files that nothing uses: {forgotten} removed, {failed} not removed; the log names them"
            )));
        }
        Ok(forgotten)
    }

    /// The files the driver holds, each with the age of its youngest bytes in seconds. Of a list of millions of keys only this is kept.
    async fn files_kept(&self) -> ApiResult<BTreeMap<Uuid, u64>> {
        let mut files = BTreeMap::new();
        let mut keep = |Kept { key, age }: Kept| {
            if let Some(file) = file_of(&key) {
                let youngest = files.entry(file).or_insert(u64::MAX);
                *youngest = age.as_secs().min(*youngest);
            }
        };
        self.storage.each_key(&mut keep).await?;
        Ok(files)
    }

    /// Which of `keys` an item of `files` names.
    async fn held(&self, keys: &[String]) -> ApiResult<HashSet<String>> {
        let q = Query {
            fields: vec!["storage".into()],
            filter: Some(json!({"storage": {"_in": keys}})),
            limit: keys.len() as i64,
            ..Query::default()
        };
        let (rows, _) = self
            .items
            .list(COLLECTION, &q, &Caller::system(None))
            .await?;
        Ok(rows
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row["storage"].as_str().map(str::to_lowercase))
            .collect())
    }
}
