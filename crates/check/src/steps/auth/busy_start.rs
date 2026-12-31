//! Issue #1948: a page loaded while the server is busy or out of reach says so. The answer to the renewal of the page that starts is a 503,
//! then a 429, then none at all: each time the page shows the message and a "Try again" button that has the focus, never the sign-in page,
//! and pressing it once the server answers opens the page that was asked for. A 401 leads to the sign-in page without a word, as ever.
//! Pictures go to `shots/review-1948/`.
//!
//! New file: the closest step, `cookie` (`cookie.rs`), is run by name in the order of the first steps and checks the real server's cookie;
//! these answers never come from the server, and `--only busy-start` runs them alone.

use crate::steps::prelude::*;
use crate::steps::users::manager_kit::pictured;
use crate::steps::users::theme_refused::{BUSY, BUSY_TEXT};

crate::steps::auto_step!("busy-start", 392, |c, r| {
    let Some(a) = c.admin else {
        return r.record("busy-start", false, "needs the browser");
    };
    let seen = checked(a).await;
    let at = a.path().await;
    // Whatever was seen, the next step starts signed in, in the window it expects.
    let _ = a.clear_size().await;
    let _ = a.goto("/admin/").await;
    match seen {
        Ok(d) => r.record("busy-start", true, d),
        Err(e) => r.record("busy-start", false, format!("{e} (at {at})")),
    }
});

const PAGE: &str = "/admin/content/articles";
const UNANSWERED: &str = "[data-testid=unanswered-page]";
const SAID: &str = "[data-testid=unanswered-error]";
const SIGN_IN: &str = "[data-testid=login-card]";

/// What happens to the renewal of a page that starts.
#[derive(Clone, Copy)]
enum Fate {
    /// The server answers with this status and the message [`BUSY_TEXT`].
    Answered(i64),
    /// The connection breaks.
    Lost,
}

/// Do `start` (open the page, or try again) and let its renewal meet its `fate`.
async fn started(a: &Admin, fate: Fate, start: impl AsyncFnOnce() -> Result<(), String>) -> Result<(), String> {
    let mut held = a.hold("/auth/refresh").await?;
    let begun = start().await;
    let asked = begun.is_ok() && a.one_held(&mut held).await;
    match fate {
        Fate::Answered(status) => {
            a.refuse(held, status, BUSY).await;
        }
        Fate::Lost => {
            a.lose(&mut held).await;
            a.let_go(held).await;
        }
    }
    begun?;
    if asked {
        Ok(())
    } else {
        Err("the page that starts did not ask for its session".into())
    }
}

/// The page says `message`, asks for no password, and its button has the focus.
async fn told(a: &Admin, message: &str) -> Result<(), String> {
    a.wait(SAID).await?;
    let focused = "document.activeElement?.dataset.testid === 'unanswered-retry'";
    a.wait_until("the focus on \"Try again\"", focused).await?;
    let (head, said, form) = (a.text(&format!("{UNANSWERED} h1")).await?, a.text(SAID).await?, a.count(SIGN_IN).await);
    let button = a.text("[data-testid=unanswered-retry]").await?;
    let title: String = a.eval("document.title").await?;
    let named = head == "Couldn’t open the admin" && title.starts_with(&head) && button.trim() == "Try again";
    if form > 0 || !named || !said.contains(message) {
        return Err(format!("under {head:?} (title {title:?}) the page says {said:?}, not {message:?}, with the button {button:?} and {form} sign-in forms"));
    }
    Ok(())
}

/// The message and the button start under the title and are as wide as each other, no text is cut off, and the button can be touched on a phone.
const LAYOUT: &str = "(() => { const q = s => document.querySelector(s), box = e => e.getBoundingClientRect(); \
    const title = q('[data-testid=unanswered-page] h1'), said = q('[data-testid=unanswered-error]'), button = q('[data-testid=unanswered-retry]'); \
    const [t, s, b] = [title, said, button].map(box), wrong = []; \
    if (Math.abs(t.left - s.left) > 1 || Math.abs(t.left - b.left) > 1) wrong.push('left edges ' + [t.left, s.left, b.left]); \
    if (Math.abs(s.width - b.width) > 1) wrong.push('widths ' + [s.width, b.width]); \
    if (b.top < s.bottom) wrong.push('the button covers the message'); \
    if (innerWidth <= 600 && b.height < 44) wrong.push('the button is ' + b.height + ' px high'); \
    if ([title, said, button].some(e => e.scrollWidth > e.clientWidth + 1)) wrong.push('text cut off'); \
    if (document.documentElement.scrollWidth > innerWidth) wrong.push('the page scrolls sideways'); \
    return innerWidth + ' px: ' + wrong.join(', '); })()";

async fn laid_out(a: &Admin) -> Result<(), String> {
    let seen: String = a.eval(LAYOUT).await?;
    match seen.ends_with(": ") {
        true => Ok(()),
        false => Err(seen),
    }
}

async fn checked(a: &Admin) -> Result<String, String> {
    let again = async || a.press("Enter").await;
    started(a, Fate::Answered(503), async || a.goto(PAGE).await).await?;
    told(a, BUSY_TEXT).await.map_err(|e| format!("after a 503: {e}"))?;
    laid_out(a).await?;
    a.at_phone(async || laid_out(a).await).await?;
    pictured(a, (1948, "busy-start")).await?;
    started(a, Fate::Answered(429), again).await?;
    told(a, BUSY_TEXT).await.map_err(|e| format!("after a 429: {e}"))?;
    started(a, Fate::Lost, again).await?;
    told(a, "Network error").await.map_err(|e| format!("without a connection: {e}"))?;
    again().await?;
    a.wait("[data-testid=app-header]").await.map_err(|e| format!("\"Try again\" once the server answers: {e}"))?;
    let path = a.path().await;
    if path != PAGE || a.count(UNANSWERED).await > 0 {
        return Err(format!("trying again opened {path}, not {PAGE}"));
    }
    started(a, Fate::Answered(401), async || a.goto(PAGE).await).await?;
    a.wait(SIGN_IN).await.map_err(|e| format!("after a 401: {e}"))?;
    let words = a.count(&format!("{UNANSWERED}, .auth-error")).await;
    if words > 0 {
        return Err("the sign-in page after a 401 shows an error".into());
    }
    // The browser still has its cookie: the 401 never came from the server.
    a.goto(PAGE).await?;
    a.wait("[data-testid=app-header]").await?;
    Ok("a page whose renewal was answered with 503, then 429, then not at all showed the message and a focused \"Try again\", and the last try opened the page that was asked for; after a 401 the sign-in page came without a word".into())
}
