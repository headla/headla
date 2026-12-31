//! Finding an element and using it in one go (issue #1673). The page may draw a part of itself anew between a wait for an
//! element and a later script that reads it, and the element is gone for a moment. So a helper never waits first and reads
//! after: [`Admin::with_element`] looks the element up and runs its script on it in the same script, and asks again when the
//! element is not there, until [`WAIT`]. When it never comes, the error names the selector.

use super::{Admin, WAIT};
use std::cell::RefCell;
use std::future::Future;
use std::time::Duration;

/// How an element is scrolled into view before it is measured.
#[derive(Clone, Copy)]
pub(super) enum Scroll {
    /// To the middle of the window.
    Center,
    /// As little as needed.
    Nearest,
}

impl Scroll {
    fn js(self) -> &'static str {
        match self {
            Scroll::Center => "el.scrollIntoView({ block: 'center', behavior: 'instant' }); ",
            Scroll::Nearest => {
                "el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' }); "
            }
        }
    }
}

/// What one look at the page found.
pub(super) enum Look<T> {
    /// The element is not there (the page may be drawing it anew): ask again.
    Gone,
    /// The element was there and its script gave this.
    Found(T),
    /// The element was there and its script threw: asking again would not help.
    Failed(String),
}

/// A script that finds `selector` and runs `body` on it (as `el`) in one go. It answers `{ gone: true }` when the element is not
/// there, `{ value }` with what `body` returns, and `{ failed }` with the message when `body` throws, so the three never look alike.
fn script(selector: &str, body: &str) -> String {
    script_with(selector, None, body)
}

/// [`script`] for two elements: `other` is looked up in the same script, and either one missing is `{ gone: true }`.
fn script_with(selector: &str, other: Option<&str>, body: &str) -> String {
    let second = other.map_or(String::new(), |o| {
        format!(
            "const other = document.querySelector({o:?}); if (!other) return {{ gone: true }}; "
        )
    });
    format!(
        "(() => {{ const el = document.querySelector({selector:?}); if (!el) return {{ gone: true }}; {second}\
         try {{ return {{ value: (() => {{ {body} }})() }}; }} catch (e) {{ return {{ failed: String(e) }}; }} }})()"
    )
}

/// Read the answer of [`script`]. The element was found unless it is `{ gone }`, so a value of the wrong kind is a failure of
/// the script on it ([`Look::Failed`]) and stops at once, like a throw.
fn look_of<T: serde::de::DeserializeOwned>(reply: serde_json::Value) -> Look<T> {
    if reply.get("gone").is_some() {
        return Look::Gone;
    }
    if let Some(why) = reply.get("failed") {
        return Look::Failed(why.as_str().unwrap_or("unknown").to_string());
    }
    let value = reply.get("value").cloned().unwrap_or_default();
    serde_json::from_value(value).map_or_else(
        |e| Look::Failed(format!("the script gave a value of the wrong kind: {e}")),
        Look::Found,
    )
}

/// Call `look` until it finds something, at most `limit`. [`Look::Gone`] is an element that is not there: ask again. A failure of
/// the look itself (the protocol) is asked again too; a script that threw on the element stops at once. When the limit passes,
/// the error names `selector`, and the last failure of a look when there was one.
async fn find_with<T, F, Fut>(selector: &str, limit: Duration, mut look: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<Look<T>, String>>,
{
    let failed = RefCell::new(None);
    let seen = &failed;
    let found = crate::wait::until(selector, limit, || {
        let next = look();
        async move {
            match next.await {
                Ok(Look::Found(v)) => Some(Ok(v)),
                Ok(Look::Failed(why)) => {
                    Some(Err(format!("the script on \"{selector}\" failed: {why}")))
                }
                Ok(Look::Gone) => None,
                Err(e) => {
                    *seen.borrow_mut() = Some(e);
                    None
                }
            }
        }
    })
    .await;
    match found {
        Ok(result) => result,
        Err(_) => {
            let why = failed
                .into_inner()
                .map_or(String::new(), |e| format!("; the last look failed: {e}"));
            Err(format!(
                "\"{selector}\" was not on the page after {} s{why}",
                limit.as_secs().max(1)
            ))
        }
    }
}

/// How many reads in a row gave the same box: a missing element (an empty read) is not still, it starts the count again.
pub(super) fn still_count(last: &str, now: &str, same: u32) -> u32 {
    if now.is_empty() || now != last {
        0
    } else {
        same + 1
    }
}

impl Admin {
    /// Run `body` (statements that end in a `return`) on the first element of `selector` and give what it returns. The element
    /// is looked up in the same script, so a redraw between two reads cannot take it away; when it is not there the look is
    /// repeated until [`WAIT`].
    pub(super) async fn with_element<T: serde::de::DeserializeOwned>(
        &self,
        selector: &str,
        body: &str,
    ) -> Result<T, String> {
        let js = script(selector, body);
        find_with(selector, WAIT, || async {
            Ok(look_of(self.eval::<serde_json::Value>(&js).await?))
        })
        .await
    }

    /// The boxes of two elements in one look, `from` after the scroll to the middle: both are measured in the same script, so a
    /// redraw between the two cannot leave the first box stale. Either one missing repeats the look until [`WAIT`].
    pub(super) async fn measure_pair(&self, from: &str, to: &str) -> Result<[[f64; 4]; 2], String> {
        let body = format!(
            "{}const a = el.getBoundingClientRect(), b = other.getBoundingClientRect(); \
             return [[a.x, a.y, a.width, a.height], [b.x, b.y, b.width, b.height]];",
            Scroll::Center.js()
        );
        let js = script_with(from, Some(to), &body);
        find_with(&format!("{from} and {to}"), WAIT, || async {
            Ok(look_of(self.eval::<serde_json::Value>(&js).await?))
        })
        .await
    }

    /// The box of the element in the window, `[x, y, width, height]`, after the scroll asked for.
    pub(super) async fn measure(&self, selector: &str, scroll: Scroll) -> Result<[f64; 4], String> {
        let body = format!(
            "{}const r = el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height];",
            scroll.js()
        );
        self.with_element(selector, &body).await
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
