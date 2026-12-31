//! The order the self-test runs its steps in, for the web admin driven in headless Chromium like a person would
//! use it: which steps share the main browser, which run in browsers of their own beside it, and what is
//! recorded when the browser or the sign-in fails. The steps themselves are in `steps/<domain>/`.

use crate::driver::Admin;
use crate::report::Report;
use crate::steps::activity::details;
use crate::steps::auth::{accounts, cookie, login, methods, providers, signin, tokens, twofactor};
use crate::steps::items::{content, datatable, decimals, typed_entry, unsaved, versions};
use crate::steps::jobs::page as jobs;
use crate::steps::mail::{emailchange, mailflows};
use crate::steps::model::{editor, indexes, one_to_one, relation_fields, rename};
use crate::steps::presentation::{controls, inputs, relations};
use crate::steps::settings::appearance;
use crate::steps::system::{pages, routes};
use crate::steps::ui::{a11y, announce, brand, header, icons, layout, phone, stable, tips};
use crate::steps::users::{language, theme, userpage};
use crate::steps::{access::permissions, browser_names};
use crate::target::Target;

/// Run each call whose step the run wants, one after another. A call that runs several steps is named by one of them: they are
/// never split (`shards/split.rs`, `TOGETHER`). The `.await` stands in each line, where the
/// architecture test of the step calls (`parallel_issues.rs`) reads it. With `in admin`, each starts in the browser as it was
/// after the sign-in.
macro_rules! wanted {
    ($r:ident in $admin:ident: $($step:literal => $call:expr,)*) => {
        $(if $r.wants($step) {
            $admin.start_again().await;
            $call;
        })*
    };
    ($r:ident: $($step:literal => $call:expr,)*) => {
        $(if $r.wants($step) {
            $call;
        })*
    };
}
pub(crate) use wanted;

/// `step` when the run wants it, else nothing.
async fn when<T>(wanted: bool, step: impl std::future::Future<Output = T>) -> Option<T> {
    if wanted {
        Some(step.await)
    } else {
        None
    }
}

/// Steps that only read: they run in their own browsers while the first steps of the main
/// browser run, so the whole self-test stays short. Each signs in on its own.
async fn alongside(t: &Target, base: &str, skipped: Vec<&'static str>) -> Report {
    let mut r = Report::without(skipped.clone());
    let mut typed = Report::default();
    let mut branded = Report::default();
    let want = |step: &str| !skipped.contains(&step);
    // The axe sweeps have a limit for each page (`axe_pages.rs`), not one for the whole list (issue #1329).
    let (light, dark, keys, laid_out, narrow, _, _) = tokio::join!(
        when(want("axe-light"), timed(a11y::sweep_all(base, false))),
        when(want("axe-dark"), timed(a11y::sweep_all(base, true))),
        when(want("keyboard"), timed(within(a11y::keyboard(base)))),
        when(
            want("shift"),
            tokio::time::timeout(EXTRA_LIMIT, stable::stable(base, &mut r))
        ),
        when(
            want("phone"),
            timed(within_for(PHONE_LIMIT, phone::sweep(base)))
        ),
        when(want("brand"), brand::brand(base, &mut branded)),
        when(want("pin"), async {
            let own = async { inputs::in_own_browser(t, base, &mut typed).await };
            let _ = tokio::time::timeout(EXTRA_LIMIT, own).await;
        }),
    );
    r.steps.extend(typed.steps);
    r.steps.extend(branded.steps);
    if let Some(narrow) = narrow {
        phone::record(&mut r, narrow);
    }
    if let Some(Err(_)) = laid_out {
        for s in ["popover", "shift", "sticky"] {
            if !r.steps.iter().any(|step| step.name == s) {
                r.record(s, false, "did not finish in time");
            }
        }
    }
    if let Some(light) = light {
        a11y::record_sweep(&mut r, "axe-light", false, light);
    }
    if let Some(dark) = dark {
        a11y::record_sweep(&mut r, "axe-dark", true, dark);
    }
    match keys {
        Some((Ok(d), took)) => r.record_timed("keyboard", true, d, took),
        Some((Err(e), took)) => r.record_timed("keyboard", false, e, took),
        None => {}
    }
    r
}

/// Run `step` and say how long it took: the steps that run side by side are recorded together
/// when all have ended, so each is timed on its own.
async fn timed<T>(step: impl std::future::Future<Output = T>) -> (T, std::time::Duration) {
    let began = std::time::Instant::now();
    let done = step.await;
    (done, began.elapsed())
}

/// The longest one of these steps may take.
const EXTRA_LIMIT: std::time::Duration = std::time::Duration::from_secs(150);

/// The longest the phone and tablet sweep may take: it opens every screen twice.
const PHONE_LIMIT: std::time::Duration = std::time::Duration::from_secs(240);

/// A step of its own browser that gives up after [`EXTRA_LIMIT`] instead of waiting for ever.
async fn within<T>(
    step: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    within_for(EXTRA_LIMIT, step).await
}

/// A step of its own browser that gives up after `limit`.
async fn within_for<T>(
    limit: std::time::Duration,
    step: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    match tokio::time::timeout(limit, step).await {
        Ok(done) => done,
        Err(_) => Err(format!("did not finish in {} s", limit.as_secs())),
    }
}

/// The steps that read and look: the main browser runs them one after another.
async fn looking(admin: &Admin, t: &Target, r: &mut Report) {
    wanted! { r in admin:
        "cookie" => cookie::session_cookie(admin, t, r).await,
        "move" => content::core_loop(admin, t, r).await,
        "admin" => pages::admin_pages(admin, r).await,
        "routes" => routes::routes(admin, r).await,
        "table" => datatable::data_table(admin, t, r).await,
        "layout" => layout::layout(admin, r).await,
        "header" => header::create_button(admin, r).await,
        "icons" => icons::icons(admin, r).await,
        "user" => userpage::user_page(admin, r).await,
        "details" => details::activity_details(admin, r).await,
        "tooltip" => tips::tooltip(admin, t, r).await,
        "badges" => tips::badges(admin, t, r).await,
    }
}

/// Only the core loop (`move`, `act`, `hud`): sign in through the page, then play it. A few seconds.
pub async fn core_loop(t: &Target, base: &str, r: &mut Report) {
    let fail = |r: &mut Report, why: String| {
        for s in ["move", "act", "hud"] {
            r.record(s, false, why.clone());
        }
    };
    let admin = match Admin::open(base).await {
        Ok(a) => a,
        Err(e) => return fail(r, format!("headless browser: {e}")),
    };
    match login::sign_in_page(&admin, r).await {
        Ok(()) => content::core_loop(&admin, t, r).await,
        Err(e) => fail(r, format!("could not sign in to the web admin: {e}")),
    }
    admin.close().await;
}

/// The steps that change the demo, in the order they run.
async fn changing(admin: &Admin, t: &Target, base: &str, r: &mut Report) {
    wanted! { r in admin:
        "permissions" => permissions::permission_grid(admin, t, r).await,
        "titles" => announce::announce(admin, base, t, r).await,
        "field-editor" => controls::controls(admin, t, r).await,
        "relation-view" => relations::relation_view(admin, r).await,
        "data-model" => editor::data_model(admin, t, r).await,
        "relation-fields" => relation_fields::relation_fields(admin, t, r).await,
        "one-to-one" => one_to_one::one_to_one(admin, t, r).await,
        "rename" => rename::rename(admin, t, r).await,
        "indexes" => indexes::indexes(admin, t, r).await,
        "sign-in-methods" => methods::sign_in_methods(admin, base, t, r).await,
    }
    if t.local().is_some() && r.wants("sign-in-providers") {
        admin.start_again().await;
        providers::sign_in_providers(admin, base, t, r).await;
    }
    wanted! { r in admin:
        "decimals" => decimals::decimals(admin, t, r).await,
        "typed-entry" => typed_entry::typed_entry(admin, t, r).await,
        "unsaved-changes" => unsaved::unsaved_changes(admin, t, r).await,
        "versions-ui" => versions::versions(admin, t, r).await,
        "themes" => theme::themes(admin, base, t, r).await,
        "languages" => language::languages(admin, base, t, r).await,
        "appearance" => appearance::appearance(admin, t, r).await,
        "tokens" => tokens::api_tokens(admin, t, r).await,
        "sessions" => accounts::sessions(admin, t, r).await,
        "twofactor" => twofactor::two_factor(admin, t, r).await,
    }
    if let Some(local) = t.local() {
        wanted! { r in admin:
            "jobs" => jobs::jobs(admin, r).await,
            "invite" => mailflows::invite(admin, t, local, r).await,
            "reset" => mailflows::reset(admin, t, local, r).await,
            "email" => emailchange::email_change(admin, t, local, r).await,
        }
    }
}

/// Sign in through the page: with its checks when the run wants the step `login`, else only as a person does.
async fn signed_in(admin: &Admin, r: &mut Report) -> Result<(), String> {
    if r.wants("login") {
        login::sign_in_page(admin, r).await
    } else {
        admin
            .sign_in("admin@example.com", crate::password::demo())
            .await
    }
}

/// Every step of the browser that the run wants.
pub async fn run(t: &Target, base: &str, r: &mut Report) {
    let fail = |r: &mut Report, first: usize, why: String| {
        for s in browser_names().into_iter().skip(first) {
            if r.wants(s) {
                r.record(s, false, why.clone());
            }
        }
    };
    let admin = match Admin::open(base).await {
        Ok(a) => a,
        Err(e) => return fail(r, 0, format!("headless browser: {e}")),
    };
    wanted! { r: "signin" => signin::signin_errors(&admin, t, r).await, }
    if let Err(e) = signed_in(&admin, r).await {
        fail(r, 2, format!("could not sign in to the web admin: {e}"));
    } else {
        r.notes.push("signed in through the login page".into());
        let skipped = r.skipped.clone();
        let (_, beside) = tokio::join!(looking(&admin, t, r), alongside(t, base, skipped));
        r.steps.extend(beside.steps);
        r.notes.extend(beside.notes);
        // The steps that carry their own `run` (a new step is a file, not a line here), while the demo is as it was made.
        crate::steps::run_autos(Some(&admin), t, base, r).await;
        changing(&admin, t, base, r).await;
    }
    admin.close().await;
}
