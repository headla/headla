//! Where the self-test puts its review pictures (issue #432): `shots/review-<issue>/` at the root of the repository. The folder is
//! absolute and built from the crate's own folder, so the folder the check runs in never decides where the pictures land, and the
//! root `.gitignore` (`/shots`) always covers it.

use std::path::{Path, PathBuf};

/// The folder of the review pictures of an issue, made if it is missing, without blocking the async runtime.
pub async fn review_dir(issue: u32) -> Result<PathBuf, String> {
    let dir = review_path(issue);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// `shots/review-<issue>` at the root of the repository, two folders up from this crate.
fn review_path(issue: u32) -> PathBuf {
    let crate_dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
    repo_root(&crate_dir)
        .join("shots")
        .join(format!("review-{issue}"))
}

/// The root of the repository: the folder that holds `crates/`.
fn repo_root(crate_dir: &Path) -> PathBuf {
    crate_dir
        .ancestors()
        .nth(2)
        .map_or_else(|| crate_dir.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
#[path = "shots_tests.rs"]
mod tests;
