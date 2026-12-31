//! A theme choice the account refuses (issue #418): the choice from the header menu is shown at once, and when the save is refused
//! the page goes back to the theme it had and an error message says why. The answers to earlier choices are ordered by the admin's
//! unit tests (`app::state::appearance::saves`). Then a choice whose save the account has not got yet when the page is reloaded
//! (issue #1804): the next page shows the choice, not the older theme of the account, and saves it again.
//!
//! The closest step is `themes` (theme.rs), which chooses from the same menu; it is at the 300-line limit, so this check is a step of
//! its own and runs after it.

use crate::driver::{Admin, Holding};
use super::theme::saved;
use crate::target::{Request, Target};
use chromiumoxide::cdp::browser_protocol::page::RemoveScriptToEvaluateOnNewDocumentParams;
use serde_json::json;

crate::steps::auto_step!("theme-refused", 397, |c, r| {
    let Some(a) = c.admin else { return };
    let result = async {
        let went_back = refused(a, c.target).await?;
        Ok::<_, String>(format!("{went_back}; {}", reloaded(a, c.target).await?))
    };
    match result.await {
        Ok(d) => r.record("theme-refused", true, d),
        Err(e) => r.record(
            "theme-refused",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
});

const CHOICE_SHOWN: &str = "document.documentElement.getAttribute('data-theme-choice') ?? ''";

/// What the server answers in place of the save: `{"title":"Service Unavailable","status":503,"detail":"The server is busy. Try
/// again in a moment.","code":"SERVICE_UNAVAILABLE","errors":[]}`, in base64.
pub(crate) const BUSY: &str = "eyJ0aXRsZSI6IlNlcnZpY2UgVW5hdmFpbGFibGUiLCJzdGF0dXMiOjUwMywiZGV0YWlsIjoiVGhlIHNlcnZlciBpcyBidXN5LiBUcnkgYWdhaW4gaW4gYSBtb21lbnQuIiwiY29kZSI6IlNFUlZJQ0VfVU5BVkFJTEFCTEUiLCJlcnJvcnMiOltdfQ==";
pub(crate) const BUSY_TEXT: &str = "The server is busy. Try again in a moment.";

async fn refused(a: &Admin, t: &Target) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=appearance-section]").await?;
    let before: String = a.eval(CHOICE_SHOWN).await?;
    if before.is_empty() {
        return Err("the page names no theme choice".into());
    }
    let choice = if before == "dark" { "light" } else { "dark" };
    a.click("[data-testid=theme-menu]").await?;
    a.wait("[data-testid=theme-menu-list]").await?;
    let mut held = a.hold("/users/me/preferences").await?;
    a.click(&format!("[data-testid=theme-{choice}]")).await?;
    let saving = a.one_held(&mut held).await;
    let shown: String = a.eval(CHOICE_SHOWN).await?;
    a.refuse(held, 503, BUSY).await;
    if !saving {
        return Err(format!("choosing {choice} sent no save"));
    }
    if shown != choice {
        return Err(format!("{choice} was chosen and the page showed {shown} while it was saved"));
    }
    let back = format!("{CHOICE_SHOWN} === '{before}'");
    a.wait_until(&format!("the page to go back to {before}"), &back)
        .await?;
    a.wait("[data-testid=toast-error]").await?;
    let said = a.text("[data-testid=toast-error]").await?;
    if said.trim() != BUSY_TEXT {
        return Err(format!("the error message reads \"{said}\""));
    }
    let kept = saved(t, &t.admin_token().await?).await["theme"].clone();
    if kept != before.as_str() {
        return Err(format!("the account holds {kept}, not {before}"));
    }
    Ok(format!("{choice} was shown at once; its save was refused, the page went back to {before} and the error said \"{BUSY_TEXT}\""))
}

/// The page after the reload stands: only a new document runs `THEMES_SEEN`.
const NEXT_PAGE: &str = "Array.isArray(window.__themes) && !!document.querySelector('[data-testid=app-header]')";

/// Every theme the page has from its first byte on, each time it changes.
const THEMES_SEEN: &str = "(() => { window.__themes = []; let last = null; \
    const note = () => { const now = document.documentElement?.getAttribute('data-theme') ?? null; \
    if (now !== last) { last = now; window.__themes.push(now); } }; \
    new MutationObserver(note).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-theme'] }); })()";

/// Has the account answered every choice of the page? The admin keeps the others in the browser for the next page.
pub(crate) const ANSWERED: &str = "!Object.keys(localStorage).some(key => key.startsWith('headla.choices.'))";
pub(crate) const FORGET: &str = "(Object.keys(localStorage).filter(key => key.startsWith('headla.choices.')).forEach(key => localStorage.removeItem(key)), true)";

/// A page reloaded before the account got the choice asks an account that still holds the older theme (issue #1804). Whatever the page
/// does, the account has its theme back at the end, after the last save was answered.
async fn reloaded(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let before = saved(t, &token).await["theme"].clone();
    let choice = if before == "dark" { "light" } else { "dark" };
    let watch = a.page.evaluate_on_new_document(THEMES_SEEN).await;
    let watch = watch.map_err(|e| e.to_string())?;
    let shown = match a.hold("/users/me/preferences").await {
        Ok(mut held) => {
            let shown = shown_after_reload(a, &mut held, choice).await;
            if shown.is_err() {
                a.lose(&mut held).await;
            }
            // The lost save must not have slipped past: it could still arrive after the theme is put back.
            let early = saved(t, &token).await["theme"].clone();
            a.let_go(held).await;
            if shown.is_ok() && early != before {
                Err(format!("the account held {early} while every save was held"))
            } else {
                shown
            }
        }
        Err(e) => Err(e),
    };
    let _ = a.page.execute(RemoveScriptToEvaluateOnNewDocumentParams::new(watch)).await;
    let answered = a.wait_until("the account to answer the choice", ANSWERED).await;
    let kept = saved(t, &token).await["theme"].clone();
    // An unanswered choice would be saved again by the next page.
    let forgotten = a.eval::<bool>(FORGET).await;
    let put_back = Request::new("PATCH", "/users/me/preferences").token(Some(&token)).body(json!({ "theme": before }));
    t.call(put_back).await;
    shown.and(answered).and(forgotten.map(|_| ()))?;
    if kept != choice {
        return Err(format!("{choice} was chosen before the reload, and the account holds {kept}"));
    }
    Ok(format!("a page reloaded before the account had the choice showed {choice} from the first paint on and saved it"))
}

/// Choose `choice`, reload the page while its save is held, and read what the next page shows. The save of the old page is lost, so
/// the one save left in `held` is the next page's own.
async fn shown_after_reload(a: &Admin, held: &mut Holding, choice: &str) -> Result<(), String> {
    a.click("[data-testid=theme-menu]").await?;
    a.wait("[data-testid=theme-menu-list]").await?;
    a.click(&format!("[data-testid=theme-{choice}]")).await?;
    if !a.one_held(held).await {
        return Err(format!("choosing {choice} sent no save"));
    }
    a.reload().await?;
    // The old page shows its header until the reload commits; only the new page has the list.
    a.wait_until("the page after the reload", NEXT_PAGE).await?;
    a.settled().await?;
    let seen: Vec<String> = a.eval("window.__themes").await?;
    if seen != [choice] {
        return Err(format!("{choice} was chosen, and the page showed {seen:?} after the reload"));
    }
    a.lose(held).await;
    if !a.one_held_by(held, "PATCH").await {
        return Err(format!("the page after the reload showed {choice} and did not save it again"));
    }
    Ok(())
}
