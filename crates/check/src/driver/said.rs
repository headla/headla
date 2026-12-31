//! What the shared assertive live region is given (issue #755): a step watches its additions, so "said exactly once" is a count, not
//! an `includes` on the text that is there at the moment (a second identical sentence changes nothing there).

use super::Admin;
use std::time::Duration;

impl Admin {
    /// From now on, every line added to the assertive live region is written down (an earlier watch is dropped).
    pub async fn watch_said(&self) -> Result<(), String> {
        self.eval::<bool>(
            "(() => { window.__said = []; window.__saidWatch?.disconnect(); \
             const live = document.querySelector('[data-testid=live-assertive]'); if (!live) return false; \
             const o = new MutationObserver(ms => ms.forEach(m => m.addedNodes.forEach(n => { \
               const t = (n.textContent || '').trim(); if (t) window.__said.push(t); }))); \
             o.observe(live, { childList: true, subtree: true }); window.__saidWatch = o; return true; })()",
        )
        .await?
        .then_some(())
        .ok_or_else(|| "the page has no assertive live region to watch".to_string())
    }

    /// Wait until `want.len()` lines were said, give a late second one time to come, and check that exactly `want` was said since the watch began.
    pub async fn expect_said(&self, want: &[&str]) -> Result<(), String> {
        self.wait_until(
            &format!("{} line(s) in the assertive region", want.len()),
            &format!("(window.__said || []).length >= {}", want.len()),
        )
        .await?;
        tokio::time::sleep(Duration::from_millis(700)).await;
        let said: Vec<String> = self.eval("window.__said || []").await?;
        if said != want {
            return Err(format!(
                "the assertive region was given {said:?}, want exactly {want:?}"
            ));
        }
        Ok(())
    }
}
