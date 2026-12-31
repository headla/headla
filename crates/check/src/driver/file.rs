//! Choosing a file for a file input (issue #228): the browser's file chooser cannot be used by a driver, so the call
//! `DOM.setFileInputFiles` gives the input its files, and the page gets the same `change` event as when a person chooses.
//! The steps of the file controls (the theme import, the file and image controls) share it.

use super::Admin;
use chromiumoxide::cdp::browser_protocol::dom::SetFileInputFilesParams;
use std::path::{Path, PathBuf};

/// A temporary file under the scratch folder of this run; the file is removed when the guard goes.
pub struct Scratch(PathBuf);

impl Scratch {
    /// Write `content` to a file called `name` (a bare file name) in a folder of this run's own.
    pub fn write(name: &str, content: &str) -> Result<Scratch, String> {
        Scratch::write_bytes(name, content.as_bytes())
    }

    /// Like [`Scratch::write`], for bytes that are not text (a picture, issue #1379).
    pub fn write_bytes(name: &str, content: &[u8]) -> Result<Scratch, String> {
        let bare = !name.is_empty() && name != ".." && !name.contains(['/', '\\']);
        if !bare {
            return Err(format!("{name:?} is not a bare file name"));
        }
        let dir = std::env::temp_dir().join(format!("headla-check-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(name);
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
        Ok(Scratch(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The path as the browser takes it: an absolute path of a file that exists.
fn checked(path: &Path) -> Result<String, String> {
    if !path.is_absolute() || !path.is_file() {
        return Err(format!(
            "{} is not an absolute path of a file",
            path.display()
        ));
    }
    Ok(path.to_string_lossy().into_owned())
}

impl Admin {
    /// Give the file input `selector` the file at `path`, as if a person had chosen it.
    pub async fn choose_file(&self, selector: &str, path: &Path) -> Result<(), String> {
        let file = checked(path)?;
        let el = self
            .page
            .find_element(selector)
            .await
            .map_err(|e| format!("no file input {selector}: {e}"))?;
        let mut params = SetFileInputFilesParams::new(vec![file]);
        params.backend_node_id = Some(el.backend_node_id);
        self.page
            .execute(params)
            .await
            .map_err(|e| format!("could not choose a file for {selector}: {e}"))?;
        Ok(())
    }

    /// Write `content` to a scratch file called `name` and choose it for the input `selector`. The returned guard keeps the
    /// file on disk: the browser reads a chosen file only when the page asks, so the caller holds the guard until the step
    /// has seen the page's reaction.
    #[must_use = "the file is removed when the guard is dropped; hold it until the page has read the file"]
    pub async fn choose_text_file(
        &self,
        selector: &str,
        name: &str,
        content: &str,
    ) -> Result<Scratch, String> {
        let file = Scratch::write(name, content)?;
        self.choose_file(selector, file.path()).await?;
        Ok(file)
    }
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
