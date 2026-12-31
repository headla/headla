//! Drive the web admin in a headless Chromium (never a visible window).

mod closing;
mod console;
mod dialogs;
mod drag;
mod editing;
mod file;
mod find;
mod focus;
mod fresh;
mod hold;
mod input;
mod launch;
mod long_lists;
mod measure;
mod menu;
pub mod parts;
mod phone;
mod picture;
pub mod pointer;
mod profile;
pub mod ready;
mod reload;
mod said;
mod settle;
#[cfg(test)]
mod signed_in;
pub mod steady;
mod still;
mod texts;

pub use file::Scratch;
pub use hold::Holding;
pub use launch::for_script;
pub use menu::noted;
pub use texts::plain;

use chromiumoxide::browser::Browser;
use chromiumoxide::Page;
use futures::StreamExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// Longest wait for something to appear. The admin boots a WebAssembly app; with a dozen browsers starting at once on a
/// busy laptop that takes up to half a minute, so the wait is generous: it only costs time when something is really missing.
pub const WAIT: Duration = Duration::from_secs(45);

pub struct Admin {
    /// The browser and its profile folder, which goes only after the browser's process ended (issue #865).
    browser: profile::Profiled<Browser>,
    pub page: Page,
    handler: tokio::task::JoinHandle<()>,
    base: String,
    /// What the page wrote to its console as an error, and the exceptions it threw.
    errors: console::Errors,
    /// Answers the JavaScript dialogs of the page itself, so none is ever drawn.
    dialogs: dialogs::Answering,
}

/// The drop guard (issue #729): a browser whose step a time limit dropped half-way is closed all the same. The process ends with its
/// handle (it is started to be killed on drop); the event loop ends here, also after [`Admin::close`], and the profile folder after
/// the browser, when the fields are dropped ([`profile::Profiled`]).
impl Drop for Admin {
    fn drop(&mut self) {
        self.dialogs.stop();
        self.handler.abort();
    }
}

impl Admin {
    /// Start headless Chromium and open the admin.
    pub async fn open(base: &str) -> Result<Admin, String> {
        Admin::open_sized(base, 1280, 800, false).await
    }

    /// Open the admin at a given viewport size, optionally with the dark colour scheme.
    pub async fn open_sized(
        base: &str,
        width: u32,
        height: u32,
        dark: bool,
    ) -> Result<Admin, String> {
        // `HEADLA_CHECK_LANGUAGE=ar`: the browser asks for that language (pictures of the admin in it).
        let language = crate::env::get("HEADLA_CHECK_LANGUAGE").ok();
        Admin::launch(base, width, height, dark, language).await
    }

    /// Open the admin in a light browser of the given size that asks for one language (a tag such as `ar`), whatever the environment says.
    pub async fn open_in_language(
        base: &str,
        width: u32,
        height: u32,
        tag: &str,
    ) -> Result<Admin, String> {
        Admin::launch(base, width, height, false, Some(tag.to_string())).await
    }

    /// Start the browser, give it the language asked for (when there is one) and open the admin.
    async fn launch(
        base: &str,
        width: u32,
        height: u32,
        dark: bool,
        language: Option<String>,
    ) -> Result<Admin, String> {
        // One profile folder for each browser: several run side by side.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let profile =
            std::env::temp_dir().join(format!("headla-check-chromium-{}-{n}", std::process::id()));
        let (browser, mut events) = Browser::launch(launch::config(&profile, width, height)?)
            .await
            .map_err(|e| format!("could not start headless Chromium: {e}"))?;
        let handler = tokio::spawn(async move { while events.next().await.is_some() {} });
        let page = browser
            .new_page("about:blank")
            .await
            .map_err(|e| e.to_string())?;
        // Always set the colour scheme: otherwise Chromium follows the system setting.
        {
            use chromiumoxide::cdp::browser_protocol::emulation::MediaFeature;
            page.emulate_media_features(vec![MediaFeature {
                name: "prefers-color-scheme".into(),
                value: if dark { "dark" } else { "light" }.into(),
            }])
            .await
            .map_err(|e| e.to_string())?;
        }
        let errors = console::listen(&page).await;
        let dialogs = dialogs::answer(&page);
        page.evaluate_on_new_document(format!("{}{}", dialogs::SCRIPT, dialogs::CLIPBOARD))
            .await
            .map_err(|e| e.to_string())?;
        if let Some(tag) = language {
            let script = format!("Object.defineProperty(navigator, 'languages', {{ get: () => ['{tag}'] }}); Object.defineProperty(navigator, 'language', {{ get: () => '{tag}' }});");
            page.evaluate_on_new_document(script)
                .await
                .map_err(|e| e.to_string())?;
        }
        page.goto(format!("{base}/admin/"))
            .await
            .map_err(|e| e.to_string())?;
        Ok(Admin {
            browser: profile::Profiled::new(browser, profile),
            page,
            handler,
            base: base.to_string(),
            errors,
            dialogs,
        })
    }

    /// The errors the page wrote to its console and the exceptions it threw so far.
    pub fn console_errors(&self) -> Vec<String> {
        self.errors.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// What the page asked with a dialog since the last call, and the driver answered itself: `alert`, `confirm` and `prompt` with their
    /// message (they open nothing), and (kind `native`) each dialog that did open, as the question of leaving a page does.
    pub async fn take_dialogs(&self) -> Vec<(String, String)> {
        let asked: Vec<Vec<String>> = self
            .eval("(window.__dialogs || []).splice(0)")
            .await
            .unwrap_or_default();
        let mut out: Vec<(String, String)> = asked
            .into_iter()
            .filter_map(|d| Some((d.first()?.clone(), d.get(1)?.clone())))
            .collect();
        out.extend((0..self.dialogs.take()).map(|_| ("native".to_string(), String::new())));
        out
    }

    pub async fn close(mut self) {
        self.dialogs.stop();
        let _ = self.browser.close().await;
        let _ = tokio::time::timeout(Duration::from_secs(5), self.browser.wait()).await;
    }

    /// Run a JavaScript expression in the page and decode its value.
    pub async fn eval<T: serde::de::DeserializeOwned>(&self, expr: &str) -> Result<T, String> {
        // A page that does not answer (it is loading, or busy) must not stop the self-test for ever.
        tokio::time::timeout(Duration::from_secs(30), self.page.evaluate(expr))
            .await
            .map_err(|_| {
                format!(
                    "the page did not answer in 30 s to: {}",
                    &expr[..expr.len().min(80)]
                )
            })?
            .map_err(|e| e.to_string())?
            .into_value::<T>()
            .map_err(|e| e.to_string())
    }

    pub async fn count(&self, selector: &str) -> usize {
        self.eval::<usize>(&format!("document.querySelectorAll({:?}).length", selector))
            .await
            .unwrap_or(0)
    }

    /// Wait until `selector` exists.
    pub async fn wait(&self, selector: &str) -> Result<(), String> {
        let start = Instant::now();
        while start.elapsed() < WAIT {
            if self.count(selector).await > 0 {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(format!("\"{selector}\" did not appear"))
    }

    /// Wait until a JavaScript condition is true (what it gives is read as true or false, so an expression that gives an element
    /// or a number counts too: without that it could never be satisfied, since a page object is not a boolean to the protocol).
    pub async fn wait_until(&self, what: &str, expr: &str) -> Result<(), String> {
        let start = Instant::now();
        let truthy = format!("!!({expr})");
        let mut said = String::new();
        while start.elapsed() < WAIT {
            match self.eval::<bool>(&truthy).await {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(e) => said = e,
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let said = self.state_of(said).await;
        Err(format!("timed out waiting for {what}{said}"))
    }

    pub async fn type_into(&self, selector: &str, text: &str) -> Result<(), String> {
        // Our own click: the browser's scroll-into-view waits for ever after a key press.
        self.click(selector).await?;
        let el = self
            .page
            .find_element(selector)
            .await
            .map_err(|e| e.to_string())?;
        el.type_str(text)
            .await
            .map_err(|e| format!("could not type into {selector}: {e}"))?;
        Ok(())
    }

    pub async fn sign_in(&self, email: &str, password: &str) -> Result<(), String> {
        // The sign-in form may still be drawing (a custom picture, a font): type into it once it is still (issue #375).
        self.wait_loaded("[data-testid=login-email]").await?;
        self.type_into("[data-testid=login-email]", email).await?;
        self.type_into("[data-testid=login-password]", password)
            .await?;
        self.click("[data-testid=login-submit]").await?;
        self.wait_loaded("[data-testid=app-header]").await
    }

    pub async fn screenshot(&self, path: &Path) -> Result<(), String> {
        let png = self.picture().await?;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, png).map_err(|e| e.to_string())?;
        crate::masks::save(self, path).await
    }

    /// Load an admin URL as a fresh page (like typing it in the address bar).
    pub async fn goto(&self, path: &str) -> Result<(), String> {
        self.page
            .goto(format!("{}{}", self.base, path))
            .await
            .map_err(|e| format!("could not open {path}: {e}"))?;
        Ok(())
    }

    /// Replace an input's value the way typing would (so the app sees it).
    pub async fn set_value(&self, selector: &str, value: &str) -> Result<(), String> {
        let body = format!(
            "const s = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; s.call(el, {value:?}); \
             el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true;"
        );
        self.with_element::<bool>(selector, &body).await.map(|_| ())
    }

    pub async fn path(&self) -> String {
        self.eval::<String>("location.pathname")
            .await
            .unwrap_or_default()
    }
}
