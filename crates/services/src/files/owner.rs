//! Whose files a place holds (issue #1863). The sweep removes the bytes that its own database does not name, so in a folder or a bucket that
//! two projects share it would remove the files of the other one. Each project has an id in its database, and the first one that starts on a
//! place writes it into a small marker beside the files. The start of another project is refused by it, and the sweep reads it again before
//! it removes anything. The marker is one more key of the [`Storage`], so every driver has it; the name is no UUID, so no sweep, that of an
//! older version included, ever took it for a file.

use super::storage::Storage;
use headla_core::*;
use headla_db::SettingsRepository;
use serde_json::json;
use std::sync::Arc;

/// The key of the marker.
pub const MARKER: &str = "headla-project";

/// How much of a marker is read: an id has 36 characters, and somebody may have edited the file.
const MOST_MARKER: u64 = 64;

/// What a marker says that holds no id.
const UNREADABLE: &str = "unknown (its marker cannot be read)";

/// Whose files the place holds, as its marker says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// There is no marker.
    Nobody,
    /// This project's.
    Own,
    /// Those of the project with this id.
    Other(String),
}

/// The marker of the place `storage` and the project of `settings`.
#[derive(Clone)]
pub struct Owner {
    storage: Arc<dyn Storage>,
    settings: Arc<dyn SettingsRepository>,
}

crate::opaque_debug!(Owner);

impl Owner {
    pub fn new(storage: Arc<dyn Storage>, settings: Arc<dyn SettingsRepository>) -> Owner {
        Owner { storage, settings }
    }

    /// Whose files the place holds now. The id of the project is read each time too: a command may have changed it.
    async fn found(&self) -> ApiResult<Found> {
        let own = self.settings.project_id().await?;
        let marker = self.storage.read_range(MARKER, 0, MOST_MARKER).await?;
        Ok(match marker.map(|bytes| id_in(&bytes)) {
            None => Found::Nobody,
            Some(id) if id.as_deref() == Some(own.as_str()) => Found::Own,
            Some(id) => Found::Other(id.unwrap_or_else(|| UNREADABLE.into())),
        })
    }

    /// Write the marker when there is none, and say whose files the place holds then. What counts is what the place says afterwards: another
    /// project may have written its marker at the same moment.
    pub async fn claim(&self) -> ApiResult<Found> {
        let found = self.found().await?;
        if found != Found::Nobody {
            return Ok(found);
        }
        let own = self.settings.project_id().await?;
        self.storage.put_new(MARKER, own.into_bytes()).await?;
        match self.found().await? {
            Found::Nobody => Err(ApiError::internal(format!(
                "the file store does not keep the marker {MARKER}"
            ))),
            found => Ok(found),
        }
    }

    /// Claim the place for a file that is about to be kept there; an error when it is another project's.
    pub(super) async fn hold(&self) -> ApiResult<()> {
        match self.claim().await? {
            Found::Other(id) => Err(ApiError::internal(format!(
                "the file store holds the files of another project ({id}), so no file is added to it"
            ))),
            _ => Ok(()),
        }
    }

    /// A conflict unless the marker names this project.
    pub(super) async fn check(&self) -> ApiResult<()> {
        let why = match self.found().await? {
            Found::Own => return Ok(()),
            Found::Nobody => format!(
                "the marker {MARKER} is missing beside the files; the next start of Headla writes it again"
            ),
            Found::Other(id) => {
                format!("the marker {MARKER} beside the files names another project, {id}")
            }
        };
        Err(ApiError::Conflict(format!("no file was removed: {why}")))
    }

    /// Make the place this project's, whoever's it was, with an entry in the activity list. Returns whose it was.
    pub async fn take_over(&self) -> ApiResult<Found> {
        let was = self.found().await?;
        if was == Found::Own {
            return Ok(was);
        }
        let own = self.settings.project_id().await?;
        let mut audit = Audit::new(&Caller::system(None), "update", "settings", "1");
        audit.before = Some(json!({"files_of_project": id_of(&was)}));
        audit.after = Some(json!({"files_of_project": own}));
        // The entry first: a take-over that nobody can read of is worse than an entry of one that failed.
        self.settings.set_project_id(&own, audit).await?;
        self.storage.put(MARKER, own.into_bytes()).await?;
        Ok(was)
    }
}

/// Give the project of `settings` a new id, with an entry in the activity list: a copy of a database is a project of its own then. Returns the
/// id before and the new one.
pub async fn new_id(settings: &dyn SettingsRepository) -> ApiResult<(String, String)> {
    let before = settings.project_id().await?;
    let after = uuid::Uuid::new_v4().to_string();
    let mut audit = Audit::new(&Caller::system(None), "update", "settings", "1");
    audit.before = Some(json!({"project_id": before}));
    audit.after = Some(json!({"project_id": after}));
    settings.set_project_id(&after, audit).await?;
    Ok((before, after))
}

/// The id a marker holds, as PostgreSQL writes it; None when it holds something else.
fn id_in(marker: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(marker).ok()?;
    uuid::Uuid::try_parse(text.trim())
        .ok()
        .map(|id| id.to_string())
}

fn id_of(found: &Found) -> Option<&str> {
    match found {
        Found::Other(id) => Some(id),
        _ => None,
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
