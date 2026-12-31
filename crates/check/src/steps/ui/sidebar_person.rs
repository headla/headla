//! The sidebar of the people who read content and files and manage nothing (issue #1895). The closest step is `sidebar-files`
//! (`sidebar_files.rs`), which works as the administrator; this one makes two people of its own, so it is a file of its own.
//!
//! * **phone menu**: for a person with only `articles` and `files` the sections are Content, which holds the articles alone, and Files, and
//!   "Text size and font" stands below them with a line of its own, not as a page of the files;
//! * **start page**: a person who may only read the files lands on the media library.
//!
//! Pictures of the menu and of the start page go to `shots/review-1895/`. What the step makes is removed on every path.

use super::sidebar_files::CONTENT_LINKS;
use crate::driver::Admin;
use crate::steps::auth::accounts::PASSWORD;
use crate::steps::users::manager_kit::{self as kit, Made, Spec};
use crate::target::Target;

crate::steps::auto_step!("sidebar-person", 94, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("sidebar-person", r, (c.target, &made, began), work).await;
});

const READER: Spec = Spec {
    email: "sidebar-reader@example.com",
    role: "Sidebar reader",
    grants: &[("articles", "select"), ("files", "select")],
};
const LIBRARIAN: Spec = Spec {
    email: "sidebar-librarian@example.com",
    role: "Sidebar librarian",
    grants: &[("files", "select")],
};

const FILES: &str = ".navbar [data-testid=nav-files]";

/// How "Text size and font" stands in the open menu: the space between its line and the last section, the space between the line and the
/// words, the line itself, and whether its icon starts where the icons of the sections start.
const APART: &str = "(() => { const box = document.querySelector('.nav-phone-only'), link = box.querySelector('a'), last = [...document.querySelectorAll('.navbar > .nav-group')].at(-1); \
    const top = e => e.getBoundingClientRect().top, icon = e => Math.round(e.querySelector('svg').getBoundingClientRect().left); \
    return { above: top(box) - last.getBoundingClientRect().bottom, below: top(link) - top(box), line: parseFloat(getComputedStyle(box).borderTopWidth), \
      level: icon(link) === icon(document.querySelector('[data-testid=nav-files]')), height: link.getBoundingClientRect().height }; })()";

#[derive(Debug, serde::Deserialize)]
struct Apart {
    above: f64,
    below: f64,
    line: f64,
    level: bool,
    height: f64,
}

/// In the phone menu on `path` the text size and font stand below the sections, set apart by a line. The window is at phone size, and the menu
/// is left open.
pub(super) async fn appearance_apart(a: &Admin, path: &str) -> Result<String, String> {
    a.goto(path).await?;
    a.wait(FILES).await?;
    a.open_menu("[data-testid=toggle-nav]", "[data-testid=nav-scrim]").await?;
    a.settled().await?;
    let seen: Apart = a.eval(APART).await?;
    if seen.above < 8.0 || seen.below < 8.0 || seen.line < 1.0 || !seen.level || seen.height < 44.0 {
        return Err(format!("in the phone menu on {path} the text size and font are not apart from the sections: {seen:?}"));
    }
    Ok("in the phone menu a line sets the text size and font apart from the sections above".into())
}

/// The menu of the person who reads articles and files.
async fn reader(a: &Admin) -> Result<String, String> {
    let groups: String = a.eval("[...document.querySelectorAll('.navbar > .nav-group')].map(g => g.dataset.testid).join(' ')").await?;
    if groups != "nav-group-content nav-group-files" {
        return Err(format!("the sections of a person with articles and files are {groups:?}"));
    }
    let links: String = a.eval(CONTENT_LINKS).await?;
    if links != "nav-articles" {
        return Err(format!("Content of a person with articles and files holds {links:?}, not only the articles"));
    }
    let dir = crate::shots::review_dir(1895).await?;
    a.at_phone(async || {
        let said = appearance_apart(a, "/admin/content/articles").await?;
        a.screenshot(&dir.join("menu-reader-390.png")).await?;
        Ok(said)
    })
    .await
}

/// The start page of the person who may only read the files.
async fn librarian(a: &Admin) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.wait_until("the media library as the start page", "location.pathname === '/admin/files'").await?;
    a.wait("[data-testid=media-search]").await?;
    kit::pictured(a, (1895, "start-files-only")).await
}

/// Every signed-in person may read some of the demo's content, so the role `id` is refused the collections `others`: its person then sees
/// only what the role is granted.
async fn without(t: &Target, id: &str, others: &[&str]) -> Result<(), String> {
    let token = kit::admin(t).await?;
    for collection in others {
        kit::rule(t, &token, id, (collection, "select", "deny")).await?;
    }
    Ok(())
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    let role = kit::seed(t, made, &READER).await?;
    without(t, &role, &["authors", "site_settings"]).await?;
    let role = kit::seed(t, made, &LIBRARIAN).await?;
    without(t, &role, &["articles", "authors", "site_settings"]).await?;
    let a = kit::open_seeing(base, (READER.email, PASSWORD), FILES).await?;
    let menu = reader(&a).await;
    a.close().await;
    let menu = menu?;
    let a = kit::open_seeing(base, (LIBRARIAN.email, PASSWORD), FILES).await?;
    let start = librarian(&a).await;
    a.close().await;
    start.map_err(|e| format!("a person who may only read the files: {e}"))?;
    Ok(format!("{menu}, for a person with articles and files only; a person who may only read the files lands on the media library"))
}
