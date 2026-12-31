//! A step that reloads the page goes on only in the new document (issue #1837). The old page stays until the reload
//! commits, so a wait for something the old page shows too (the header) could end on it: the step then passed without
//! having seen the new page, or failed on something only the new page has. The old window is marked first; the mark is
//! gone from the new document.

use super::Admin;
use std::future::Future;
use std::time::Duration;

/// Marks the window of the document that stands now. A reload makes a new window without the mark.
const MARK: &str = "(window.__reloading = true, true)";

/// Says `old` while the marked window stands and `new` in a document that does not have the mark, with its ready state.
const READ: &str = "(window.__reloading ? 'old' : 'new') + ' ' + document.readyState";

/// Whether a read of [`READ`] is the new document, fully loaded.
pub fn is_new(read: &str) -> bool {
    read == "new complete"
}

/// Call `read` until it says the new document stands, at most `limit`. A read that fails (the page is between two documents)
/// counts as not yet.
pub async fn new_document<F, Fut>(limit: Duration, mut read: F) -> Result<(), String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    crate::wait::until("the page to reload", limit, || {
        let next = read();
        async move { next.await.ok().filter(|r| is_new(r)).map(|_| ()) }
    })
    .await
}

/// The three parts of a reload in their order: mark the old window, start the reload, wait for the new document.
/// A reload that skips the mark can return on the old page before the reload commits.
pub async fn reload_in<M, T, R, Fm, Ft, Fr>(
    mark: M,
    start: T,
    read: R,
    limit: Duration,
) -> Result<(), String>
where
    M: FnOnce() -> Fm,
    Fm: Future<Output = Result<(), String>>,
    T: FnOnce() -> Ft,
    Ft: Future<Output = Result<(), String>>,
    R: FnMut() -> Fr,
    Fr: Future<Output = Result<String, String>>,
{
    mark().await?;
    start().await?;
    new_document(limit, read).await
}

impl Admin {
    /// Mark the window of the document that stands now.
    async fn mark_old(&self) -> Result<(), String> {
        self.eval::<bool>(MARK).await.map(|_| ())
    }

    /// Reload the page and return when the new document is loaded; the old one never counts.
    pub async fn reload(&self) -> Result<(), String> {
        reload_in(
            || self.mark_old(),
            || async {
                self.eval::<bool>("(location.reload(), true)")
                    .await
                    .map(|_| ())
            },
            || self.eval::<String>(READ),
            crate::wait::PAGE_LOAD,
        )
        .await
    }
}

#[cfg(test)]
#[path = "reload_tests.rs"]
mod tests;
