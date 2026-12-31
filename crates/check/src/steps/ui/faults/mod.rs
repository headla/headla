//! Layout faults, found by the self-test (issue #309). Every screen the screenshot steps visit, and the panels opened from some of them, is
//! opened at 1440 px and at 390 px and measured (`audit`): the controls of a row are as high as each other and centred, the columns of one kind
//! have one width, a block starts where the labels above it start, no text is cut off or wrapped in a button or cell, and no text shows a raw
//! key, `…` or an unset value. Each fault names the screen, the element and the numbers. A test page with a fault of each rule has to fail
//! (`fixture`), so the check cannot pass a page whatever it looks like. The way to turn a rule off for something that is meant is in `audit`.

pub(crate) mod audit;
mod filters;
mod fixture;
mod ids_fixture;
pub(crate) mod measured;

use crate::driver::Admin;
use crate::report::Report;
use crate::steps::ui::a11y::{open_still as open, PAGES};

// The step this file defines: it carries its own `run` and its own browser, so no list names it (issue #295).
crate::steps::auto_step!("layout-faults", 276, |c, r| {
    let began = std::time::Instant::now();
    match tokio::time::timeout(LIMIT, sweep(c.base)).await {
        Ok(done) => record(r, done, began.elapsed()),
        Err(_) => r.record_timed(
            "layout-faults",
            false,
            format!("did not finish in {} s", LIMIT.as_secs()),
            began.elapsed(),
        ),
    }
});

/// The longest the sweep may take: it opens every screen twice.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(240);

/// The widths of the pictures: a desktop, a small laptop and a phone. The laptop width is measured for the lists only (`AT_1280`).
const SIZES: [(u32, u32); 3] = [(1440, 900), (1280, 800), (390, 844)];

/// The lists whose cells and headings were cut at 1280 px (issue #1061: articles, activity, the data model).
const AT_1280: [&str; 3] = ["/admin/content/articles", "/admin/activity", "/admin/model"];

/// The right panel of a list opened (and left open when it already is), so the card is as narrow as it gets (issue #1061).
const PANEL: &str = "open:[data-testid=toggle-aside]";

/// Screens with something opened in them: (path, what to do first), each step `click:SELECTOR`, `open:SELECTOR` (click a toggle that is
/// not yet on), `wait:SELECTOR`, `aside:open` or `scope:SELECTOR` (the faults are looked for in that part only: the form card of the item
/// page, whose side panel has faults of its own that issue drafts track).
const STATES: [(&str, &[&str]); 5] = [
    ("/admin/webhooks", &[]),
    ("/admin/content/articles", &[PANEL]),
    // The article form with the side panel open: the Markdown field has a narrower column (issue #365).
    (
        "/admin/content/articles/1",
        &["aside:open", "wait:.md-field", "scope:.item-card"],
    ),
    ("/admin/model", &[PANEL]),
    (
        "/admin/model/articles",
        &["wait:[data-testid=look-picker]"],
    ),
];

/// Do what a state asks for.
async fn prepare(a: &Admin, steps: &[&str]) -> Result<(), String> {
    for step in steps {
        match step.split_once(':') {
            Some(("click", selector)) => a.click(selector).await?,
            Some(("open", selector)) => {
                a.wait(selector).await?;
                let on = format!("document.querySelector({selector:?}).classList.contains('active')");
                if !a.eval::<bool>(&on).await? {
                    a.click(selector).await?;
                }
            }
            Some(("wait", selector)) => a.wait(selector).await?,
            // Only the part of the page the faults are looked for in (`scope_of`).
            Some(("scope", _)) => {}
            // The side panel may be open from the screen before: it is opened only when it is shut.
            Some(("aside", _)) => {
                if !a.eval::<bool>("!!document.querySelector('.shell.aside-open')").await? {
                    a.click("[data-testid=toggle-aside]").await?;
                }
            }
            _ => return Err(format!("not a step: {step}")),
        }
    }
    a.settled().await
}

/// Close the right panel of the page that is open, so the screens after it are measured as a person finds them: the toggle is pressed and
/// the panel is waited for until it is shut.
async fn shut(a: &Admin) -> Result<(), String> {
    let off = "(() => { const b = document.querySelector('[data-testid=toggle-aside]'); if (b && b.classList.contains('active')) b.click(); return true; })()";
    a.eval::<bool>(off).await?;
    let gone = "(() => { const b = document.querySelector('[data-testid=toggle-aside]'); return !b || !b.classList.contains('active'); })()";
    for _ in 0..50 {
        if a.eval::<bool>(gone).await? {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("the right panel did not close".to_string())
}

/// The part of the page a state looks at: its `scope:` step, else the whole page. A part that is not on the page is a fault: the faults of the
/// whole page would hide that nothing of it was measured (issue #1208).
fn scope_of(steps: &[&str]) -> String {
    let root = steps.iter().find_map(|s| s.strip_prefix("scope:"));
    match root {
        Some(sel) => format!(
            "((part) => part ? {}(part) : ['the part to measure, ' + {sel:?} + ', is not on the page'])(document.querySelector({sel:?}))",
            audit::AUDIT
        ),
        None => audit::script(),
    }
}

/// The faults of the page that is open, each starting with where it is.
async fn faults(a: &Admin, place: &str, script: &str) -> Vec<String> {
    match a.eval::<Vec<String>>(script).await {
        Ok(list) => list.into_iter().map(|f| format!("{place}: {f}")).collect(),
        Err(e) => vec![format!("{place}: could not measure: {e}")],
    }
}

/// Sign-in badges the list shows: signing in writes one, and its label is the longest of the activity in Arabic.
const SIGN_INS: &str = "[...document.querySelectorAll('.badge[data-code=login]')].filter((b) => b.getClientRects().length > 0).length";

/// The activity list at 390 px in Arabic, the language with the widest badges (issue #380): a browser that asks for it, signed in (which writes
/// the sign-in entry the list must show), and the faults of the list.
async fn in_arabic(base: &str) -> Result<Vec<String>, String> {
    let a = Admin::open_in_language(base, 390, 844, "ar").await?;
    let found = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        open(&a, "/admin/activity").await?;
        if a.eval::<u32>(SIGN_INS).await? == 0 {
            return Err("the list shows no sign-in badge, so the widest badge was not measured".to_string());
        }
        let mut list = faults(&a, "/admin/activity at 390 px in ar", &audit::script()).await;
        // Arabic runs from right to left: there the rows of the filters end on the left (issue #1208).
        list.extend(filters::wrapped(&a, filters::LAPTOP, " in ar").await);
        Ok(list)
    }
    .await;
    a.close().await;
    found
}

/// One screen in one state at `width`: its faults go to `found` and it is counted in `measured` (a screen that does not open is a fault).
async fn measure(a: &Admin, (path, steps): (&str, &[&str]), width: u32, (found, measured): (&mut Vec<String>, &mut usize)) {
    let place = format!("{path} at {width} px");
    let opened = async {
        open(a, path).await?;
        prepare(a, steps).await
    }
    .await;
    match opened {
        Ok(()) => {
            found.extend(faults(a, &place, &scope_of(steps)).await);
            // The articles list has numbers (ID, Views): the header check has to have measured some, or it checks nothing.
            // (a phone shows cards, with no header)
            if width >= 1000 && path == "/admin/content/articles" && steps.is_empty() && a.eval::<u32>("window.__numbersMeasured || 0").await.unwrap_or(0) == 0 {
                found.push(format!("{place}: the header check measured no numeric column"));
            }
            *measured += 1;
        }
        Err(e) => found.push(format!("{place}: {e}")),
    }
    // The panel is shut after the screen, also when the screen did not open fully, so the next one is measured as a person finds it.
    if steps.iter().any(|s| *s == PANEL || *s == "aside:open") {
        if let Err(e) = shut(a).await {
            found.push(format!("{place}: {e}"));
        }
    }
}

/// Every screen and state at each width: the number measured and the faults.
async fn sweep(base: &str) -> Result<(String, usize, Vec<String>), String> {
    let a = Admin::open_sized(base, SIZES[0].0, SIZES[0].1, false).await?;
    let mut found = vec![];
    let proof = fixture::check(&a).await;
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo())
        .await?;
    let mut measured = 0;
    for (width, height) in SIZES {
        a.resize(width, height).await?;
        let screens = PAGES.iter().map(|p| (*p, &[][..])).chain(STATES);
        for (path, steps) in screens {
            if width == 1280 && !AT_1280.contains(&path) {
                continue;
            }
            measure(&a, (path, steps), width, (&mut found, &mut measured)).await;
        }
    }
    let (windows, wrong) = filters::check(&a).await;
    measured += windows;
    found.extend(wrong);
    // One browser at a time: the sweep's closes before the Arabic one opens.
    a.close().await;
    match in_arabic(base).await {
        Ok(list) => {
            found.extend(list);
            measured += 1;
        }
        Err(e) => found.push(format!("/admin/activity at 390 px in ar: {e}")),
    }
    Ok((proof?, measured, found))
}

fn record(
    r: &mut Report,
    done: Result<(String, usize, Vec<String>), String>,
    took: std::time::Duration,
) {
    match done {
        Ok((proof, n, found)) if found.is_empty() => r.record_timed(
            "layout-faults",
            true,
            format!("{n} screens measured at 1440 px and 390 px (the lists at 1280 px too), the activity filters from 1440 px to 1024 px, beside the open panel and in the largest text too (a wrapped days box ends with the row above it, a long pick moves nothing), the activity list at 390 px in Arabic: the controls of a row are as high as each other and centred, columns of one kind have one width, blocks start where their labels start, no hint is squeezed into a narrow column, no part of a form field lies over another, no text is cut off, covered by a pinned column or wrapped in a button or cell, no text shows a key, \"…\" or an unset value; {proof}"),
            took,
        ),
        Ok((_, _, found)) => r.record_timed(
            "layout-faults",
            false,
            format!("{} faults: {}", found.len(), found.join(" | ")),
            took,
        ),
        Err(e) => r.record_timed("layout-faults", false, e, took),
    }
}
