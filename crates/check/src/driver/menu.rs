//! Opening a menu the way a person does (issue #556): wait until the page is still, press the menu's button, see its list come and
//! stay until the page is still again. When the list does not come, or comes and goes again, the button is pressed once more (the
//! presses themselves are [`press`], apart from the browser so a test drives them), and what happened is said: what took the press (an
//! element over the button) and what the page did to the list (drawn, then removed). A step that needed a second press passes, and its
//! report line names the reason, so a page that closes its menu by itself is seen, not hidden.
//!
//! The cause looked for in #556: the admin closes a menu only on a press of its button, a click on the layer around the open list,
//! Escape, a click on an entry, or when the component that holds it is drawn anew (its open state goes with it). The watch below logs
//! each of these, so the report of a run in which a menu closed by itself names which one it was. In 20 runs after the fix no menu of
//! the admin closed by itself. The menus that "did not open" were disabled buttons: a renewed access token loaded every page again and
//! put the stored values back over typed text (fixed in `AppState::token`). A press now says when its button was disabled.

mod press;

pub use press::noted;

use super::Admin;
use press::MenuPage;
use std::time::Duration;

/// How long one press has for its list to appear.
const ONE_PRESS: Duration = Duration::from_secs(5);

/// A watch on the page: every list or button that is drawn or removed, every change of an `aria-expanded` (a menu whose list is
/// the button with `[aria-expanded=true]` is drawn and removed by that attribute alone), and every click, goes into
/// `window.__menuWatch.log` with the milliseconds since the watch began.
fn watch(button: &str, list: &str) -> String {
    format!(
        "(() => {{ const w = window; if (w.__menuWatch) {{ w.__menuWatch.obs.disconnect(); document.removeEventListener('click', w.__menuWatch.click, true); }} \
         const log = [], t0 = performance.now(), at = () => Math.round(performance.now() - t0); \
         const is = (n, s) => n.nodeType === 1 && (n.matches(s) || n.querySelector(s)); \
         const name = (e) => e ? (e.dataset && e.dataset.testid) || (e.className && String(e.className)) || e.tagName.toLowerCase() : 'nothing'; \
         const obs = new MutationObserver((ms) => {{ for (const m of ms) {{ \
           if (m.type === 'attributes') {{ log.push(name(m.target) + ' aria-expanded=' + m.target.getAttribute('aria-expanded') + ' at ' + at() + ' ms'); continue; }} \
           for (const n of m.addedNodes) {{ if (is(n, {list:?})) log.push('list drawn at ' + at() + ' ms'); }} \
           for (const n of m.removedNodes) {{ if (is(n, {list:?})) log.push('list removed at ' + at() + ' ms'); \
             if (is(n, {button:?})) log.push('button redrawn at ' + at() + ' ms'); }} }} }}); \
         obs.observe(document.body, {{ childList: true, subtree: true, attributes: true, attributeFilter: ['aria-expanded'] }}); \
         const click = (e) => log.push('click on ' + name(e.target) + ' at ' + at() + ' ms'); \
         document.addEventListener('click', click, true); \
         w.__menuWatch = {{ obs, click, log, name }}; return true; }})()"
    )
}

/// Why a press of the button may not reach it: it is disabled (a click on it is no click at all), or something lies on top at its
/// middle; '' when the button is pressable. The button is scrolled into view first, as the click does, so a button below the fold
/// is not taken for one under a layer.
fn on_top(button: &str) -> String {
    format!(
        "(() => {{ const b = document.querySelector({button:?}); if (!b) return 'there was no button'; \
         if (b.disabled) return 'the button was disabled'; \
         b.scrollIntoView({{ block: 'nearest', inline: 'nearest', behavior: 'instant' }}); const r = b.getBoundingClientRect(); \
         const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
         return top && b.contains(top) ? '' : window.__menuWatch.name(top) + ' lay over the button'; }})()"
    )
}

/// The log of the watch, and the watch stopped.
const STOP: &str = "(() => { const w = window.__menuWatch; if (!w) return ''; w.obs.disconnect(); \
    document.removeEventListener('click', w.click, true); window.__menuWatch = null; return w.log.join(', '); })()";

/// The menu of `button` in the browser; `list` is a selector of its list or of the entry to pick in it.
struct Live<'a> {
    a: &'a Admin,
    button: &'a str,
    list: &'a str,
}

impl MenuPage for Live<'_> {
    async fn shown(&self) -> bool {
        self.a.count(self.list).await > 0
    }

    async fn press(&self) -> Result<String, String> {
        let covered: String = self.a.eval(&on_top(self.button)).await?;
        self.a.click(self.button).await?;
        Ok(covered)
    }

    async fn came(&self) -> bool {
        crate::wait::until("the menu", ONE_PRESS, || async {
            self.shown().await.then_some(())
        })
        .await
        .is_ok()
    }

    async fn stays(&self) -> bool {
        // Still means five frames in a row with the same page and no animation: a redraw that takes the list away is done by then.
        self.a.settled().await.is_ok() && self.shown().await
    }

    async fn happened(&self) -> String {
        self.a
            .eval("window.__menuWatch ? window.__menuWatch.log.splice(0).join(', ') : ''")
            .await
            .unwrap_or_default()
    }

    async fn choose(&self) -> Result<bool, String> {
        if !self.shown().await {
            return Ok(false);
        }
        let point = self.a.point_of(self.list).await?;
        self.a.click_at(point, self.list).await.map(|()| true)
    }
}

impl Admin {
    /// Open the menu of `button` and wait until `list` (a selector of its list, or of an entry in it) is there and stays until the
    /// page is still. Gives what the report should say about it: nothing when the first press opened it for good.
    pub async fn open_menu(&self, button: &str, list: &str) -> Result<String, String> {
        self.watched(button, list, |live| async move { press::open(&live).await })
            .await
    }

    /// Open the menu of `button` and click `entry` in it while it is on the page; what the report should say, as [`Admin::open_menu`].
    pub async fn pick_from_menu(&self, button: &str, entry: &str) -> Result<String, String> {
        self.watched(
            button,
            entry,
            |live| async move { press::pick(&live).await },
        )
        .await
    }

    /// Run `presses` on the menu with the watch on the page; the watch is stopped on every way out, an error included.
    async fn watched<'a, F, Fut>(
        &'a self,
        button: &'a str,
        list: &'a str,
        presses: F,
    ) -> Result<String, String>
    where
        F: FnOnce(Live<'a>) -> Fut,
        Fut: std::future::Future<Output = Result<String, String>>,
    {
        self.settled().await?;
        self.wait(button).await?;
        self.eval::<bool>(&watch(button, list)).await?;
        let done = presses(Live {
            a: self,
            button,
            list,
        })
        .await;
        let log: String = self.eval(STOP).await.unwrap_or_default();
        match done {
            Ok(note) => {
                if !note.is_empty() {
                    // In the run's log too, for a step that does not put it in its report line.
                    eprintln!("{button}: {note}");
                }
                Ok(note)
            }
            Err(e) if log.is_empty() => Err(format!("{list} on {button}: {e}")),
            Err(e) => Err(format!("{list} on {button}: {e}; then {log}")),
        }
    }
}

#[cfg(test)]
mod press_tests;
