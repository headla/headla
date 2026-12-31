//! Drive the web admin in WebKit (issue #390), next to the Chromium of `driver/`: the browser engine of Safari behaves differently
//! with cookies (it keeps no `Secure` cookie from a plain `http://` address), and only WebKit can show that. WebKit is driven through
//! the standard WebDriver protocol of its own driver (`WebKitWebDriver`), which is plain JSON over HTTP, so no browser library is
//! needed. The browser runs on a display in memory (`start.rs`) and never shows a window.

mod find;
mod start;

use crate::driver::WAIT;
use serde_json::{json, Value};
use start::Driver;
use std::time::{Duration, Instant};

/// How long the browser may take to start (WebKit without a graphics card takes some 25 seconds on the check machine).
const OPEN: Duration = Duration::from_secs(120);

/// The key under which WebDriver names an element.
const ELEMENT: &str = "element-6066-11e4-a52e-4f735466cecf";

/// The admin in a WebKit browser. [`WebKit::close`] ends the session; the driver and the browser stop when it is dropped.
pub struct WebKit {
    driver: Driver,
    session: String,
    base: String,
    /// How long one command may take to be answered (loading a page is one command, so it has the time of a page).
    answer: Duration,
    /// How long an element may take to appear.
    appear: Duration,
}

/// What WebDriver asks for to start the browser of `found`: it runs under automation and says so.
fn capabilities(browser: &std::path::Path) -> Value {
    json!({"capabilities": {"alwaysMatch": {"webkitgtk:browserOptions": {
        "binary": browser.to_string_lossy(), "args": ["--automation"]}}}})
}

impl WebKit {
    /// Start WebKit for the admin at `base` (`http://127.0.0.1:<port>`).
    pub async fn open(base: &str) -> Result<WebKit, String> {
        let found = find::find(|n| crate::env::get(n).ok(), |p| std::fs::canonicalize(p))?;
        let driver = Driver::start(&found).await?;
        let made = tokio::time::timeout(
            OPEN,
            driver
                .api
                .call("POST", "/session", Some(&capabilities(&found.browser))),
        )
        .await
        .map_err(|_| format!("WebKit did not start within {} s", OPEN.as_secs()))?;
        let session = made.json()["value"]["sessionId"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| format!("WebKit did not start: {}", said(&made.json())))?;
        Ok(WebKit {
            driver,
            session,
            base: base.trim_end_matches('/').to_string(),
            answer: WAIT,
            appear: WAIT,
        })
    }

    /// One command of the session; the `value` of its answer, or the driver's error.
    async fn command(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, String> {
        let at = format!("/session/{}{path}", self.session);
        let call = self.driver.api.call(method, &at, body.as_ref());
        // A driver or a browser that hangs must not stop the self-test for ever.
        let answer = tokio::time::timeout(self.answer, call).await.map_err(|_| {
            format!(
                "WebKit {method} {path}: the driver did not answer within {} s",
                self.answer.as_secs()
            )
        })?;
        if answer.status == 0 {
            return Err(format!(
                "WebKit {method} {path}: no connection to WebKitWebDriver"
            ));
        }
        let all = answer.json();
        if answer.ok() {
            Ok(all["value"].clone())
        } else {
            Err(format!("WebKit {method} {path}: {}", said(&all)))
        }
    }

    /// Load an admin path as a fresh page.
    pub async fn goto(&self, path: &str) -> Result<(), String> {
        let url = format!("{}{path}", self.base);
        self.command("POST", "/url", Some(json!({"url": url})))
            .await
            .map(|_| ())
    }

    /// Reload the page, as the person does with the reload button.
    pub async fn reload(&self) -> Result<(), String> {
        self.command("POST", "/refresh", Some(json!({})))
            .await
            .map(|_| ())
    }

    /// The value of a JavaScript expression in the page.
    pub async fn eval(&self, expression: &str) -> Result<Value, String> {
        let script = format!("return ({expression});");
        self.command(
            "POST",
            "/execute/sync",
            Some(json!({"script": script, "args": []})),
        )
        .await
    }

    /// Wait until an element matches `selector`. The error has what the driver said last when the page could not be asked.
    pub async fn wait(&self, selector: &str) -> Result<(), String> {
        let started = Instant::now();
        let js = format!("!!document.querySelector({selector:?})");
        let mut fault = String::new();
        while started.elapsed() < self.appear {
            match self.eval(&js).await {
                Ok(Value::Bool(true)) => return Ok(()),
                // The page answers (again): an earlier error, as while a page loads, is not the cause.
                Ok(_) => fault.clear(),
                Err(e) => fault = format!(" ({e})"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(format!(
            "{selector} did not appear in WebKit within {} s{fault}",
            self.appear.as_secs()
        ))
    }

    async fn element(&self, selector: &str) -> Result<String, String> {
        self.wait(selector).await?;
        let found = self
            .command(
                "POST",
                "/element",
                Some(json!({"using": "css selector", "value": selector})),
            )
            .await?;
        found[ELEMENT]
            .as_str()
            .map(|id| format!("/element/{id}"))
            .ok_or_else(|| format!("WebKit found no element {selector}: {found}"))
    }

    /// Type `text` into the field `selector`, key by key.
    pub async fn type_into(&self, selector: &str, text: &str) -> Result<(), String> {
        let at = self.element(selector).await?;
        self.command("POST", &format!("{at}/value"), Some(json!({"text": text})))
            .await
            .map(|_| ())
    }

    /// Click the element `selector`.
    pub async fn click(&self, selector: &str) -> Result<(), String> {
        let at = self.element(selector).await?;
        self.command("POST", &format!("{at}/click"), Some(json!({})))
            .await
            .map(|_| ())
    }

    /// Every cookie of the page, as WebDriver gives them (`name`, `path`, `secure`, `httpOnly`, `sameSite`, ...).
    pub async fn cookies(&self) -> Result<Vec<Value>, String> {
        let all = self.command("GET", "/cookie", None).await?;
        Ok(all.as_array().cloned().unwrap_or_default())
    }

    /// End the session: the browser closes.
    pub async fn close(self) {
        let _ = self.command("DELETE", "", None).await;
    }
}

/// The message of a WebDriver error answer.
fn said(answer: &Value) -> String {
    let value = &answer["value"];
    match (value["error"].as_str(), value["message"].as_str()) {
        (Some(error), Some(message)) => format!("{error}: {message}"),
        _ => answer.to_string(),
    }
}

#[cfg(test)]
#[path = "webkit_tests.rs"]
mod tests;
