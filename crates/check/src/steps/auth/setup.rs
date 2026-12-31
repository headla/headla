//! Issue #5: a project with no superuser shows the setup page, the API refuses
//! everything else, the setup makes the first superuser, and it closes for good.
//! Runs against its own empty project (its own schema, removed afterwards).

use super::login_panel::names_the_version;
use super::signin::SIGNED_OUT_LOOK;
use crate::driver::Admin;
use crate::report::Report;
use crate::runner::serve_local;
use crate::steps::ui::faults::measured::light_shots;
use crate::target::{Request, Target};
use headla::libs::services::auth::breach::digest;
use headla::Config;
use headla_testkit::range_service::RangeService;
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("setup", 560)];

const EMAIL: &str = "owner@example.com";
const PASSWORD: &str = "owner pass for 2026 shop";

/// The look of the switch while it holds the keyboard focus, as a list of faults: the ring is on the track and starts where the boxes above
/// it start, as far under the last box as the label of a field is, the track stands at the first line of the words, and no word of the
/// label stands alone on its last line. `capital` is the middle and the top of the capital letters of the first line, 0.73 em high.
const SWITCH_LOOK: &str = "(() => { const out = [], q = id => document.querySelector(`[data-testid=${id}]`), b = q('setup-breach-check'); \
    const ringed = e => { const s = getComputedStyle(e); return s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2; }; \
    const capital = n => { const r = document.createRange(); r.selectNodeContents(n); const l = r.getClientRects()[0], middle = (l.top + l.bottom) / 2; \
        return { middle, top: middle - 0.365 * parseFloat(getComputedStyle(n.parentElement).fontSize) }; }; \
    const track = b.querySelector('.switch-track'), t = track.getBoundingClientRect(), look = getComputedStyle(track); \
    const ring = parseFloat(look.outlineWidth) + parseFloat(look.outlineOffset); \
    const box = q('setup-confirm').closest('.field').querySelector('.input, .field-box').getBoundingClientRect(); \
    const words = b.querySelector('.switch-label').firstChild, lines = {}; \
    if (!b.matches(':focus-visible')) out.push('the switch does not hold the focus'); \
    if (!ringed(track)) out.push('the track of the focused switch has no ring'); \
    if (ringed(b)) out.push('the focused switch has a frame around its words'); \
    if (Math.abs(t.left - ring - box.left) > 1) out.push(`the ring starts at ${t.left - ring}, the boxes at ${box.left}`); \
    const label = document.createTreeWalker(q('setup-email').closest('.field').querySelector('.label'), NodeFilter.SHOW_TEXT).nextNode(); \
    const usual = capital(label).top - q('setup-project').closest('.field').querySelector('.input, .field-box').getBoundingClientRect().bottom; \
    if (Math.abs(t.top - ring - box.bottom - usual) > 2) out.push(`the ring is ${t.top - ring - box.bottom} under the box, a label ${usual}`); \
    const off = capital(words).middle - (t.top + t.bottom) / 2; \
    if (Math.abs(off) > 1) out.push(`the first line of the label is ${off} off the middle of the track`); \
    for (const w of words.data.matchAll(/\\S+/g)) { const r = document.createRange(); r.setStart(words, w.index); r.setEnd(words, w.index + w[0].length); \
        const top = Math.round(r.getBoundingClientRect().top); lines[top] = (lines[top] || 0) + 1; } \
    if (Object.values(lines).some(n => n === 1)) out.push('a word of the label stands alone on its line'); return out; })()";

/// Before setup: the API refuses everything but the setup and the ping.
async fn closed_api(t: &Target) -> Result<(), String> {
    let items = t.call(Request::new("GET", "/items/articles")).await;
    let login = t.call(Request::new("POST", "/auth/login")).await;
    let ping = t.call(Request::new("GET", "/server/ping")).await;
    let code = |r: &crate::target::Response| r.body.as_ref().map(|b| b["code"].clone());
    if items.status != 403
        || code(&items) != Some("SETUP_REQUIRED".into())
        || login.status != 403
        || ping.status != 200
    {
        return Err(format!(
            "before setup: items {} {}, login {}, ping {}",
            items.status, items.text, login.status, ping.status
        ));
    }
    foreign_page(t).await
}

/// A page of another website that is open in the operator's browser gets no permission and makes no account (issue #1862).
async fn foreign_page(t: &Target) -> Result<(), String> {
    let from = |method| Request::new(method, "/setup").header("origin", "https://evil.example");
    let asked = from("OPTIONS").header("access-control-request-method", "POST");
    let asked = t.call(asked).await;
    let body = json!({"project_name": "Theirs", "email": "x@example.com", "password": "a second owner pass 99"});
    let sent = t.call(from("POST").body(body.clone())).await;
    if !asked.cors.is_empty() || sent.status != 403 || !sent.cors.is_empty() {
        return Err(format!(
            "a foreign page: the preflight allows \"{}\", its setup answers {} {}",
            asked.cors, sent.status, sent.text
        ));
    }
    // A page whose own name was pointed at this server after it was loaded: the browser calls its request same-origin (issue #1891).
    let name = "evil.example:8800";
    let rebound = Request::new("POST", "/setup").header("host", name);
    let rebound = rebound.header("origin", &format!("http://{name}"));
    let sent = t.call(rebound.body(body)).await;
    if sent.status != 403 || !sent.text.contains("HEADLA_PUBLIC_URL") {
        let (status, text) = (sent.status, sent.text);
        return Err(format!("a rebound name: its setup answers {status} {text}"));
    }
    Ok(())
}

/// The page shows the rules, refuses a weak password, then makes the project.
async fn through_the_page(a: &Admin) -> Result<(), String> {
    // A browser at the address of the server gets the setup page, which names no version (issue #1374).
    a.goto("/").await?;
    a.wait("[data-testid=setup-page]").await?;
    let dir = crate::shots::review_dir(1374).await?;
    light_shots(a, &dir, "setup-from-the-root", SIGNED_OUT_LOOK).await?;
    a.set_media(false, false).await?;
    a.resize(1280, 800).await?;
    if names_the_version(&a.text("body").await?) {
        return Err("the setup page names the version to someone signed out".into());
    }
    // Before a password is typed no rule is met or broken: plain bullets, no tick and no cross (issue #342).
    let neutral: bool = a
        .eval("(() => { const l = [...document.querySelectorAll('[data-testid=setup-rules] li')]; return l.length === 2 && l.every(li => li.dataset.ok === '' && !!li.querySelector('.rule-dot') && !li.querySelector('svg')); })()")
        .await?;
    if !neutral {
        return Err("the password rules show a tick or a cross before a password is typed".into());
    }
    a.type_into("[data-testid=setup-project]", "Corner Shop")
        .await?;
    a.type_into("[data-testid=setup-email]", EMAIL).await?;
    a.type_into("[data-testid=setup-password]", "short").await?;
    a.wait_until(
        "a checklist with nothing ticked",
        "document.querySelectorAll('[data-testid=setup-rules] li[data-ok=true]').length === 1",
    )
    .await?;
    a.type_into("[data-testid=setup-confirm]", "short").await?;
    a.click("[data-testid=setup-submit]").await?;
    a.wait("[data-testid=setup-error]").await?;
    let weak = a.text("[data-testid=setup-error]").await?;
    // The error is about the form as it was sent: a change of a field takes it away, so it never contradicts the ticked rules.
    // The project name with digits is long enough and still not allowed: one rule ticked (the
    // length), the one about the name and the email not.
    a.set_value("[data-testid=setup-password]", "corner shop 2026 2026")
        .await?;
    a.wait_until("no error of the form that was sent before the change", "!document.querySelector('[data-testid=setup-error]')")
        .await?;
    a.wait_until(
        "the project name is not accepted as a password",
        "(() => { const l = document.querySelectorAll('[data-testid=setup-rules] li'); \
         return l.length === 2 && l[0].dataset.ok === 'true' && l[1].dataset.ok === 'false'; })()",
    )
    .await?;
    a.set_value("[data-testid=setup-password]", PASSWORD)
        .await?;
    a.set_value("[data-testid=setup-confirm]", PASSWORD).await?;
    a.wait_until(
        "every rule ticked",
        "document.querySelectorAll('[data-testid=setup-rules] li[data-ok=true]').length === 2",
    )
    .await?;
    breach_switch(a).await?;
    a.click("[data-testid=setup-submit]").await?;
    a.wait("[data-testid=app-header]").await?;
    if !weak.contains("at least 15") {
        return Err(format!("the weak password was answered with \"{weak}\""));
    }
    Ok(())
}

/// The leaked-password switch (issue #1512): off, with a label, a hint and a place to tap of 44 px, at 390 and 1440 px.
async fn breach_switch(a: &Admin) -> Result<(), String> {
    const SWITCH: &str = "[data-testid=setup-breach-check]";
    for width in [390, 1440] {
        a.resize(width, 900).await?;
        let seen: String = a
            .eval(&format!("(() => {{ const b = document.querySelector('{SWITCH}'); if (!b) return 'missing'; \
                 const r = b.getBoundingClientRect(); const note = document.getElementById(b.getAttribute('aria-describedby') || ''); \
                 const label = b.querySelector('.switch-label'); \
                 return [b.getAttribute('aria-checked'), r.height >= 44, !!note && note.textContent.trim().length > 0, \
                 !!label && label.textContent.trim().length > 0, document.documentElement.scrollWidth <= window.innerWidth].join(','); }})()"))
            .await?;
        if seen != "false,true,true,true,true" {
            return Err(format!("the leaked-password switch at {width} px is \"{seen}\" (want off, 44 px, hint, label, no side scroll)"));
        }
    }
    // Enter on the switch only turns it on: it must not submit the form (every field is valid here, so a submit would close the setup with the check off).
    a.tab_to("setup-breach-check", 12).await?;
    a.press("Enter").await?;
    a.wait_until("the switch is on",&format!("document.querySelector('{SWITCH}').getAttribute('aria-checked') === 'true'")).await?;
    // A form that is being sent is still shown, with its button disabled, until the server has answered (issue #1715).
    a.settled().await?;
    let form: String = a
        .eval("(() => { const b = document.querySelector('[data-testid=setup-page] [data-testid=setup-submit]'); \
             return !b ? 'gone' : b.disabled ? 'being sent' : 'waiting'; })()")
        .await?;
    if form != "waiting" {
        return Err(format!("Enter on the leaked-password switch submitted the setup form: it is {form}"));
    }
    let dir = crate::shots::review_dir(1715).await?;
    light_shots(a, &dir, "setup-breach-switch", &format!("[...{SIGNED_OUT_LOOK}, ...{SWITCH_LOOK}]")).await?;
    // The header shows the project and the owner only on a wide screen: go back to it for the steps that follow.
    a.resize(1280, 800).await
}

/// The setup asked the leaked-password service once, for the password it was sent with, and gave five characters of its digest.
fn asked_once(leaks: &RangeService) -> Result<(), String> {
    let asked: Vec<String> = leaks.asked().into_iter().map(|(prefix, _)| prefix).collect();
    if asked != [&digest(PASSWORD)[..5]] {
        return Err(format!("the setup with the leaked-password switch on asked the service for {asked:?} (want the first five characters of one digest)"));
    }
    Ok(())
}

/// After setup: closed for good, the owner signs in, the project has its name.
async fn after(t: &Target, a: &Admin) -> Result<String, String> {
    // From the page of the server itself: another website gets a 403 (`foreign_page`).
    let again = t
        .call(
            Request::new("POST", "/setup").header("host", "localhost").header("origin", "http://localhost").body(json!({"project_name": "Other", "email": "x@example.com", "password": "a second owner pass 99"})),
        )
        .await;
    let status = t.call(Request::new("GET", "/setup")).await;
    let name = t.call(Request::new("GET", "/settings")).await;
    let token = t.login(EMAIL, PASSWORD).await;
    let demo = t.login("admin@example.com", crate::password::demo()).await;
    let saved = t
        .call(Request::new("GET", "/settings").token(token.as_deref()))
        .await;
    let switch = &saved.data()["check_breached_passwords"];
    let title = a.text("[data-testid=app-header]").await?;
    if again.status != 409
        || status.data()["needed"] != false
        || name.data()["project_name"] != "Corner Shop"
        || switch != true
        || token.is_none()
        || demo.is_some()
    {
        return Err(format!(
            "after setup: second setup {}, needed {}, name {}, leaked-password switch {switch}, owner sign-in {}, demo sign-in {}",
            again.status,
            status.data()["needed"],
            name.data()["project_name"],
            token.is_some(),
            demo.is_some()
        ));
    }
    if !title.contains("Corner Shop") || !title.contains(EMAIL) {
        return Err(format!(
            "the header does not show the project and the owner: {title}"
        ));
    }
    Ok("signed in as the new owner, and the header shows \"Corner Shop\"".into())
}

async fn checked() -> Result<String, String> {
    // The step turns the leaked-password check on, so its server asks a stand-in on this machine and never the real service.
    let leaks = RangeService::start("", axum::http::StatusCode::OK).await?;
    let cfg = Config {
        pwned_url: leaks.url.clone(),
        ..Config::for_check(std::process::id(), "setup", false)?
    };
    let (started, base) = serve_local(cfg).await?;
    let target = Target::Local(Box::new(started));
    let result = run(&target, &base, &leaks).await;
    if let Some(local) = target.local() {
        local.discard().await;
    }
    result
}

async fn run(t: &Target, base: &str, leaks: &RangeService) -> Result<String, String> {
    closed_api(t).await?;
    let a = Admin::open(base).await?;
    let result = async {
        through_the_page(&a).await?;
        asked_once(leaks)?;
        after(t, &a).await
    }
    .await;
    let at = a.path().await;
    a.close().await;
    result.map_err(|e| format!("{e} (at {at})"))
}

pub async fn check(r: &mut Report) {
    match checked().await {
        Ok(d) => r.record("setup", true, format!("an empty project refuses the API (403 SETUP_REQUIRED) except /setup and the ping; a page of another website gets no permission and a 403; the setup page lists the password rules (15 characters, no letter-and-number rule, not the project name or the email), refused a weak password and the project name with digits, then made the project and its first superuser and signed in; {d}; a second setup answers 409 SETUP_CLOSED, there are no demo logins")),
        Err(e) => r.record("setup", false, e),
    }
}
