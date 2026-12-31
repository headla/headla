//! Reading what an element says (issue #882): the read and the wait for a text use one property, `innerText`, so a wait can
//! never pass on text the read then does not see. A read that fails (the protocol, the page's script) is an error, never an
//! empty text that a step would report as a missing label.

use super::{Admin, WAIT};
use std::cell::RefCell;
use std::future::Future;
use std::time::Duration;

/// Call `read` until what it gives satisfies `want` and return that text, at most `limit`. When the limit passes, the error
/// names `what` and the last text read (or the last read's error), so a report shows what the page said instead.
pub async fn text_when<F, Fut>(
    what: &str,
    limit: Duration,
    mut read: F,
    want: impl Fn(&str) -> bool,
) -> Result<String, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let last = RefCell::new(Ok(String::new()));
    let (seen, want) = (&last, &want);
    let found = crate::wait::until(what, limit, || {
        let next = read();
        async move {
            let now = next.await;
            let hit = now.as_deref().is_ok_and(want);
            let text = hit.then(|| now.clone().unwrap_or_default());
            *seen.borrow_mut() = now;
            text
        }
    })
    .await;
    found.map_err(|timed_out| match last.into_inner() {
        Ok(text) => format!("{timed_out}; the page says \"{text}\""),
        Err(e) => format!("{timed_out}; the last read failed: {e}"),
    })
}

/// `text` without the isolation marks U+2066 to U+2069 that Fluent puts around each placeable, and without outer spaces: the
/// words a reader sees, for a step that compares a whole text built from placeables (issue #1055).
pub fn plain(text: &str) -> String {
    text.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
        .trim()
        .to_string()
}

impl Admin {
    /// What the element `selector` says (`innerText`); an element that is not there says `""`. A failed read is an error.
    pub async fn text(&self, selector: &str) -> Result<String, String> {
        self.eval::<String>(&format!(
            "(document.querySelector({:?}) || {{}}).innerText || ''",
            selector
        ))
        .await
    }

    /// Wait until the element `selector` says something `want` accepts (read as [`Admin::text`] reads) and return it.
    pub async fn text_when(
        &self,
        selector: &str,
        want: impl Fn(&str) -> bool,
    ) -> Result<String, String> {
        text_when(
            &format!("the text of \"{selector}\""),
            WAIT,
            || self.text(selector),
            want,
        )
        .await
    }
}

#[cfg(test)]
#[path = "texts_tests.rs"]
mod tests;
