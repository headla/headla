//! The local disk as a place for files (issue #3): one folder, one file for each key. A key is checked before it becomes a path (no `/`, no `..`), a
//! file is written under a temporary name and moved into place so a reader never sees half of it, and the disk is used on a blocking thread.
//! On Unix the folder and the files are made for the account Headla runs as only (issue #1497, `headla_core::files::private`): another
//! account of the machine would read them past every grant and row policy.

use super::storage::{valid_key, within, Kept, Storage};
use async_trait::async_trait;
use headla_core::files::private;
use headla_core::*;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Files kept in a folder of the local disk.
pub struct LocalDisk {
    root: PathBuf,
}

crate::opaque_debug!(LocalDisk);

impl LocalDisk {
    /// A store in `root` (the folder is made when the first file is kept).
    pub fn new(root: impl Into<PathBuf>) -> LocalDisk {
        LocalDisk { root: root.into() }
    }

    /// The rights of the folder (`0755`) when it exists and other accounts of the machine have any of them. The driver leaves them as they
    /// are: the operator may have a reason. Windows keeps the rights of its folder, and Headla does not read them.
    pub fn open_to_others(&self) -> Option<String> {
        #[cfg(unix)]
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(&self.root).ok()?.permissions(),
        );
        #[cfg(not(unix))]
        let mode = 0;
        (mode & 0o077 != 0).then(|| format!("{:04o}", mode & 0o777))
    }

    fn path(&self, key: &str) -> ApiResult<PathBuf> {
        if valid_key(key) {
            Ok(self.root.join(key))
        } else {
            Err(ApiError::internal("not a storage key"))
        }
    }
}

fn disk(e: std::io::Error) -> ApiError {
    tracing::error!(error = %e, "file store");
    ApiError::internal("the file store failed")
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|_| ApiError::internal("the file store stopped"))?
        .map_err(disk)
}

/// None for a file that is not there.
fn found<T>(read: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

/// The whole file, or the refusal of one with more than `most` bytes: nothing of it is read then. The size is that of the open file, which another
/// one that is moved into its place does not change.
fn whole(from: &Path, most: u64) -> std::io::Result<ApiResult<Option<Vec<u8>>>> {
    let Some(mut file) = found(std::fs::File::open(from))? else {
        return Ok(Ok(None));
    };
    let size = file.metadata()?.len();
    if let Err(refused) = within(size, most) {
        return Ok(Err(refused));
    }
    let mut out = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    file.read_to_end(&mut out)?;
    Ok(Ok(Some(out)))
}

/// At most `len` bytes of the file from `start` on: only those are read, through a buffer no larger than they are.
fn ranged(from: &Path, start: u64, len: u64) -> std::io::Result<Option<Vec<u8>>> {
    let Some(mut file) = found(std::fs::File::open(from))? else {
        return Ok(None);
    };
    let size = file.metadata()?.len();
    let len = len.min(size.saturating_sub(start));
    let mut out = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    if len > 0 {
        file.seek(SeekFrom::Start(start))?;
        file.take(len).read_to_end(&mut out)?;
    }
    Ok(Some(out))
}

/// The keys in `root`: files with a name that is a key (a temporary file starts with a dot, so it is never one), with their age.
fn listed(root: &Path) -> std::io::Result<Vec<Kept>> {
    let entries = match std::fs::read_dir(root) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        other => other?,
    };
    let mut kept = vec![];
    for entry in entries {
        let entry = entry?;
        let key = entry.file_name().to_string_lossy().into_owned();
        // A file forgotten while the folder is read is not listed.
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || !valid_key(&key) {
            continue;
        }
        let age = meta.modified()?.elapsed().unwrap_or_default();
        kept.push(Kept { key, age });
    }
    Ok(kept)
}

/// How many names in `root` start with `dotted`. Only the names are read, never the files: a store may hold very many (issue #1579).
fn copies_in(root: &Path, dotted: &str) -> std::io::Result<usize> {
    let Some(entries) = found(std::fs::read_dir(root))? else {
        return Ok(0);
    };
    let mut copies = 0;
    for entry in entries {
        let name = entry?.file_name();
        copies += usize::from(name.to_string_lossy().starts_with(dotted));
    }
    Ok(copies)
}

#[async_trait]
impl Storage for LocalDisk {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.path(key)?;
        let (root, name) = (self.root.clone(), key.to_string());
        blocking(move || private::write(&root, &name, &bytes).map(|_| ())).await
    }

    async fn put_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        self.path(key)?;
        let (root, name) = (self.root.clone(), key.to_string());
        blocking(move || private::write_once(&root, &name, &bytes)).await
    }

    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        let from = self.path(key)?;
        blocking(move || whole(&from, most)).await?
    }

    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        let from = self.path(key)?;
        blocking(move || Ok(found(std::fs::metadata(&from))?.map(|m| m.len()))).await
    }

    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        let from = self.path(key)?;
        blocking(move || ranged(&from, start, len)).await
    }

    async fn forget(&self, key: &str) -> ApiResult<()> {
        let (root, own) = (self.root.clone(), self.path(key)?);
        let dotted = format!("{key}.");
        blocking(move || {
            match std::fs::remove_file(&own) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            let Ok(entries) = std::fs::read_dir(&root) else {
                return Ok(());
            };
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with(&dotted) {
                    std::fs::remove_file(entry.path())?;
                }
            }
            Ok(())
        })
        .await
    }

    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        let root = self.root.clone();
        blocking(move || listed(&root)).await
    }

    async fn copies(&self, key: &str) -> ApiResult<usize> {
        self.path(key)?;
        let (root, dotted) = (self.root.clone(), format!("{key}."));
        blocking(move || copies_in(&root, &dotted)).await
    }
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
