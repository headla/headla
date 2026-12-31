//! The JavaScript dialogs of the page (`alert`, `confirm`, `prompt` and the "Leave site?" question of `beforeunload`) are answered by the
//! driver itself, so that no dialog is ever drawn on anybody's screen and a step never waits for a person:
//!
//! - `alert`, `confirm` and `prompt` are replaced in every page by functions that open nothing (a `confirm` says no, a `prompt` says
//!   nothing) and note what was asked ([`SCRIPT`]);
//! - a dialog that does open (the question of `beforeunload` cannot be replaced) is answered through the DevTools protocol with
//!   `Page.handleJavaScriptDialog`: the leaving is accepted. The event `Page.javascriptDialogOpening` that says a dialog opened cannot be
//!   read by this version of the protocol client (Chromium sends it without the `frameId` the client requires, and the client drops what it
//!   cannot read, so a client that waits for the event waits for ever), so the answer is tried every 50 ms: Chromium refuses it when no
//!   dialog is open, and takes it when one is.
//!
//! What was asked is kept, so that a step can check the page asked.

use chromiumoxide::cdp::browser_protocol::page::HandleJavaScriptDialogParams;
use chromiumoxide::Page;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The page script that replaces the dialogs that can be replaced; what they were asked is kept in `window.__dialogs`.
pub const SCRIPT: &str = "(() => { const note = (kind, message) => { (window.__dialogs = window.__dialogs || []).push([kind, String(message)]); }; \
    window.alert = (m) => { note('alert', m); }; window.confirm = (m) => { note('confirm', m); return false; }; \
    window.prompt = (m) => { note('prompt', m); return null; }; })();";

/// How often the driver tries to answer a dialog that is open.
const EVERY: Duration = Duration::from_millis(50);

/// The dialogs the driver answered through the protocol, and the task that answers them.
pub struct Answering {
    answered: Arc<Mutex<u32>>,
    task: tokio::task::JoinHandle<()>,
}

/// Answer every dialog of `page` from now on.
pub fn answer(page: &Page) -> Answering {
    let answered = Arc::new(Mutex::new(0));
    let (page, count) = (page.clone(), answered.clone());
    let task = tokio::spawn(async move {
        loop {
            // Accepted: the page leaves. Refused (an error) when no dialog is open: nothing to answer.
            if page
                .execute(HandleJavaScriptDialogParams::new(true))
                .await
                .is_ok()
            {
                if let Ok(mut n) = count.lock() {
                    *n += 1;
                }
            }
            tokio::time::sleep(EVERY).await;
        }
    });
    Answering { answered, task }
}

impl Answering {
    /// How many dialogs the driver answered through the protocol since the last call.
    pub fn take(&self) -> u32 {
        self.answered
            .lock()
            .map(|mut n| std::mem::take(&mut *n))
            .unwrap_or(0)
    }

    /// Stop answering (the browser is closing).
    pub fn stop(&self) {
        self.task.abort();
    }
}

/// The clipboard of the test browser (issue #262). A headless Chromium refuses `navigator.clipboard.writeText` (the page is never focused),
/// so a copy button reports that it could not copy. Every page gets a clipboard that keeps the text in `window.__copied` and resolves;
/// a step checks what a copy button put on it. The self-test does not use a real clipboard.
pub const CLIPBOARD: &str =
    "Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { \
    writeText: (text) => { window.__copied = String(text); return Promise.resolve(); }, \
    readText: () => Promise.resolve(window.__copied || '') } });";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_replaces_the_three_dialogs_that_can_be_replaced() {
        for name in ["alert", "confirm", "prompt"] {
            assert!(SCRIPT.contains(&format!("window.{name} =")), "{name}");
        }
        assert!(SCRIPT.contains("return false;") && SCRIPT.contains("return null;"));
    }
}
