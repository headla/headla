//! Issue #1234: leaving the data model page while an import runs. The import's request is held, the page is left, and the answer
//! comes when the dialog is gone: the toast still says what was imported, the page wrote no error and the admin goes on answering.
//! While an import runs the dialog itself cannot be closed: Cancel and the close button are off, and Escape and a click beside the
//! dialog do nothing, with the keyboard focus kept in the dialog; a refused import turns them on again. Pictures of the running
//! import at 1440 and 390 px go to `HEADLA_CHECK_SHOTS` (`import-running-*`).
//!
//! The closest step is `model-import` (`import.rs`), whose file and dialog this one uses; it is at the length limit.

use super::import::{close, model_file, open_with, remove, NAMES};
use crate::driver::Admin;
use crate::target::Target;

crate::steps::auto_step!("model-import-left", 401, |c, r| {
    let Some(a) = c.admin else {
        return r.record("model-import-left", false, "needs the browser");
    };
    let before = a.console_errors().len();
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("model-import-left", true, d),
        Err(e) => {
            let errors = a.console_errors().split_off(before);
            r.record("model-import-left", false, format!("{e} (at {}; the console: {errors:?})", a.path().await));
        }
    }
});

/// The request of an import; the check of a file before it ends in `?preview=true`, so it is not held.
const CALL: &str = "/model/import";

/// What the server answers in place of an import: `{"title":"Service Unavailable","status":503,"detail":"The server is busy. Try
/// again in a moment.","code":"SERVICE_UNAVAILABLE","errors":[]}`, in base64.
const BUSY: &str = "eyJ0aXRsZSI6IlNlcnZpY2UgVW5hdmFpbGFibGUiLCJzdGF0dXMiOjUwMywiZGV0YWlsIjoiVGhlIHNlcnZlciBpcyBidXN5LiBUcnkgYWdhaW4gaW4gYSBtb21lbnQuIiwiY29kZSI6IlNFUlZJQ0VfVU5BVkFJTEFCTEUiLCJlcnJvcnMiOltdfQ==";

/// Whether Cancel and the close button are off, and whether the keyboard focus is in the dialog (all false when it is closed).
const STATE: &str = "(() => { const m = document.querySelector('[data-testid=import-modal]'); if (!m) return [false, false, false]; \
  return [m.querySelector('.modal-foot .btn-default').disabled, m.querySelector('.modal-close').disabled, m.contains(document.activeElement)]; })()";

/// The button drawn in the file box has the ground of a button that is off, as Cancel has.
const ALIKE: &str = "(() => { const g = s => getComputedStyle(document.querySelector('[data-testid=import-modal] ' + s)).backgroundColor; \
  return g('.drop-again') === g('.modal-foot .btn-default'); })()";

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.login("admin@example.com", crate::password::demo()).await.ok_or("no administrator token")?;
    let file = model_file(t, &token).await;
    let result = async {
        left(a, &file).await?;
        kept_open(a, &file).await
    }
    .await;
    remove(t, &token).await;
    result.map(|()| "an import whose page was left ends with its toast and no error, and a running import keeps its dialog open until it is answered".into())
}

/// Leave the page while the import's request is held, then let it go.
async fn left(a: &Admin, file: &str) -> Result<(), String> {
    a.goto("/admin/model").await?;
    open_with(a, file, "[data-testid=import-new]").await?;
    let before = a.console_errors().len();
    let mut held = a.hold(CALL).await?;
    a.click("[data-testid=import-run]").await?;
    let sent = a.one_held(&mut held).await;
    // The dialog covers the sidebar, so its link is followed from the page, as the Back button of the browser would leave.
    let gone = async {
        a.eval::<bool>("(document.querySelector('[data-testid=nav-activity]').click(), true)").await?;
        a.wait_until("the page to be left", "location.pathname === '/admin/activity' && !document.querySelector('[data-testid=import-modal]')").await
    }
    .await;
    a.let_go(held).await;
    gone?;
    if !sent {
        return Err("Import sent no request".into());
    }
    a.wait_toast("Data model imported").await?;
    // The imported collections come into the sidebar above this link and move it, so a click before that lands on one of them.
    for name in NAMES {
        a.wait(&format!(".nav-link[href$='/content/{name}']")).await?;
    }
    a.click("[data-testid=nav-users]").await?;
    a.wait_until("the next page", "location.pathname === '/admin/users' && !!document.querySelector('[data-testid=page-title]')").await?;
    a.settled().await?;
    match a.console_errors().get(before) {
        Some(e) => Err(format!("the page wrote an error after it was left: {e}")),
        None => Ok(()),
    }
}

/// While the import runs nothing closes the dialog; once it is refused, Cancel does again.
async fn kept_open(a: &Admin, file: &str) -> Result<(), String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.goto("/admin/model").await?;
        open_with(a, file, "[data-testid=import-nothing-new]").await?;
        let mut held = a.hold(CALL).await?;
        a.click("[data-testid=import-run]").await?;
        let sent = a.one_held(&mut held).await;
        let tried = try_to_close(a, w).await;
        a.refuse(held, 503, BUSY).await;
        tried?;
        if !sent {
            return Err("Import sent no request".into());
        }
        a.wait("[data-testid=import-modal] [data-testid=error-alert]").await?;
        let after: (bool, bool, bool) = a.eval(STATE).await?;
        if after.0 || after.1 {
            return Err(format!("{w} px: after a refused import (Cancel off, close off, focus inside) is {after:?}"));
        }
        close(a).await?;
    }
    Ok(())
}

async fn try_to_close(a: &Admin, w: u32) -> Result<(), String> {
    a.wait("[data-testid=import-run][aria-busy=true]").await?;
    a.frames(2).await?;
    // Cancel fades to its new ground, so its colour is read until it has arrived.
    a.wait_until("the button of the file box to look off like Cancel", ALIKE).await?;
    if a.count("[data-testid=import-nothing-new]").await > 0 {
        return Err(format!("{w} px: a running import says that there is nothing to add"));
    }
    if let Some(path) = crate::env::review_shot(&format!("import-running-{w}")) {
        a.screenshot(&path).await?;
    }
    a.press("Tab").await?;
    a.press("Escape").await?;
    a.eval::<bool>("(document.querySelector('.overlay').click(), true)").await?;
    a.frames(2).await?;
    let state: (bool, bool, bool) = a.eval(STATE).await?;
    if state != (true, true, true) {
        return Err(format!("{w} px: while an import runs, (Cancel off, close off, focus inside) is {state:?}"));
    }
    Ok(())
}
