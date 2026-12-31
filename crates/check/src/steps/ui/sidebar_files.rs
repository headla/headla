//! The Files section of the sidebar (issue #1847): Files is no collection of the project, so Content lists only the collections and Files
//! has a section of its own after Content and before Manage.
//!
//! * **place**: the sections are Content, Files, Manage in this order; `nav-files` is in its own section and not in Content;
//! * **closing**: its heading closes and opens it, and a page of the files opens it again;
//! * **breadcrumbs**: the library, a file in it and a file that is not there have none (issue #1895);
//! * **settings**: the settings of Files do not offer a folder or a place in the sidebar, those of Articles do (issue #1895);
//! * **phone**: the text size and font stand apart from the sections, below them (issue #1895);
//! * **icons only**: no headings, and Files is still shown;
//! * **pictures** (when the run asks for them): an article page and the library, light and dark, 1440 and 390 wide, and icons only.

use super::sidebar_person::appearance_apart;
use crate::clean;
use crate::driver::Admin;
use crate::report::Report;
use crate::steps::files::library::shot;
use crate::steps::files::open_file::stored_picture;
use crate::target::Target;

crate::steps::auto_step!("sidebar-files", 92, |c, r| {
    if let Some(admin) = c.admin {
        sidebar_files(admin, c.target, r).await;
    }
});

/// The file whose page is opened, removed on every path.
const FILE: &str = "selftest-sidebar-files.png";
const NAMES: clean::Names<'static> = clean::Names { files: &[FILE], ..clean::Names::NONE };

const ORDER: &str = "[...document.querySelectorAll('.navbar > .nav-group')].map(g => g.dataset.testid.replace('nav-group-', '')).join(',')";
/// The tooltip of an icon-only button.
const TIP: &str = "#icon-tooltip";
const HEAD: &str = "[data-testid='nav-toggle-files']";
/// The links of Content, by their test names with a comma between them.
pub(super) const CONTENT_LINKS: &str = "[...document.querySelectorAll(\"[data-testid='nav-group-content'] .nav-link\")].map(l => l.dataset.testid).join(',')";
const FILES_SHOWN: &str = "(() => { const e = document.querySelector(\"[data-testid='nav-group-files'] [data-testid=nav-files]\"); return !!e && e.getClientRects().length > 0; })()";

async fn start(a: &Admin, path: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=app-navbar] .nav-group-head").await?;
    a.wait("[data-testid=nav-files]").await
}

async fn open_state(a: &Admin, open: bool, what: &str) -> Result<(), String> {
    let js = format!("document.querySelector(\"{HEAD}\")?.getAttribute('aria-expanded') === '{open}'");
    a.wait_until(what, &js).await
}

async fn place(a: &Admin) -> Result<String, String> {
    start(a, "/admin/content/articles").await?;
    let order: String = a.eval(ORDER).await?;
    let links: String = a.eval(CONTENT_LINKS).await?;
    let heading: String = a.eval(&format!("document.querySelector(\"{HEAD}\")?.textContent || ''")).await?;
    if order != "content,files,main" || links.contains("nav-files") || !a.eval::<bool>(FILES_SHOWN).await? || heading.trim() != "Files" {
        return Err(format!("sections {order}, Content holds {links}, Files heading {heading:?}"));
    }
    Ok("Files has its own section between Content and Manage and is not in Content".into())
}

async fn closing(a: &Admin) -> Result<String, String> {
    start(a, "/admin/content/articles").await?;
    a.click(HEAD).await?;
    open_state(a, false, "Files to close").await?;
    if a.eval::<bool>(FILES_SHOWN).await? {
        return Err("Files is closed but its entry is drawn".into());
    }
    a.goto("/admin/files").await?;
    a.wait("[data-testid=media-search]").await?;
    open_state(a, true, "the page of the files to open its section").await?;
    Ok("the heading closes and opens Files, and a file page opens it".into())
}

/// No page of the files has breadcrumbs; the page of an article has them, so the check can fail.
async fn no_breadcrumbs(a: &Admin, file: i64) -> Result<(), String> {
    let (stored, gone) = (format!("/admin/files/{file}"), "/admin/files/999999999".to_string());
    let pages = [
        ("/admin/content/articles/1".to_string(), "[data-testid=breadcrumbs]", 1),
        ("/admin/files".to_string(), "[data-testid=media-search]", 0),
        (stored, "[data-testid=media-details]", 0),
        (gone, "[data-testid=file-missing]", 0),
    ];
    for (path, ready, want) in pages {
        a.goto(&path).await?;
        a.wait(ready).await?;
        a.settled().await?;
        let found = a.count("[data-testid=breadcrumbs]").await;
        if found != want {
            return Err(format!("{path} has {found} breadcrumbs, not {want}"));
        }
    }
    Ok(())
}

/// A folder and a place move a collection in the sidebar; Files has a section of its own, so its settings do not offer them.
async fn settings(a: &Admin) -> Result<String, String> {
    for (collection, want) in [("articles", 1), ("files", 0)] {
        a.goto(&format!("/admin/model/{collection}")).await?;
        a.wait("[data-testid=collection-label]").await?;
        a.settled().await?;
        let found = (a.count("[data-testid=collection-group]").await, a.count("[data-testid=collection-sort]").await);
        if found != (want, want) {
            return Err(format!("the settings of {collection} have {found:?} of the folder and the place in the sidebar, not {want} each"));
        }
    }
    Ok("the settings of Files offer no folder and no place in the sidebar, those of Articles do".into())
}

/// A picture without the tooltip of the button that was clicked last: it would hide the first heading of the sidebar.
async fn plain_shot(a: &Admin, name: &str) -> Result<(), String> {
    a.mouse_away().await?;
    a.wait_until("no tooltip over the picture", &format!("!document.querySelector('{TIP}')")).await?;
    shot(a, name).await
}

async fn icons_only(a: &Admin) -> Result<String, String> {
    start(a, "/admin/files").await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until("the sidebar to collapse", "document.querySelector('[data-testid=app-navbar]').getBoundingClientRect().width < 100").await?;
    let headings: bool = a.eval("[...document.querySelectorAll('.nav-group-head')].every(h => h.getClientRects().length === 0)").await?;
    let shown: bool = a.eval(FILES_SHOWN).await?;
    plain_shot(a, "sidebar-files-icons-1440").await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until("the sidebar to expand", "document.querySelector('[data-testid=app-navbar]').getBoundingClientRect().width > 200").await?;
    if !headings || !shown {
        return Err(format!("icons only: headings hidden {headings}, Files shown {shown}"));
    }
    Ok("with icons only Files has no heading and is still shown".into())
}

/// The pictures: both pages, light and dark, wide and on a phone (the menu open).
async fn pictures(a: &Admin) -> Result<(), String> {
    if crate::env::review_shot("x").is_none() {
        return Ok(());
    }
    let (w, h): (i64, i64) = (a.eval("innerWidth").await?, a.eval("innerHeight").await?);
    for theme in ["light", "dark"] {
        for (page, path) in [("article", "/admin/content/articles"), ("library", "/admin/files")] {
            start(a, path).await?;
            // A new page drops the attribute, so it is set on each one.
            a.eval::<bool>(&format!("(document.documentElement.setAttribute('data-theme', '{theme}'), true)")).await?;
            plain_shot(a, &format!("sidebar-files-{page}-{theme}-1440")).await?;
            a.resize(390, 844).await?;
            a.open_menu("[data-testid=toggle-nav]", "[data-testid=nav-scrim]").await?;
            plain_shot(a, &format!("sidebar-files-{page}-{theme}-390")).await?;
            a.resize(w as u32, h as u32).await?;
        }
    }
    a.eval::<bool>("(document.documentElement.removeAttribute('data-theme'), true)").await?;
    cards(a).await?;
    a.resize(w as u32, h as u32).await
}

/// The settings of Files and the permissions of the Editor, light, in windows tall enough for the whole card.
async fn cards(a: &Admin) -> Result<(), String> {
    for (name, path, card) in [
        ("settings", "/admin/model/files", "[data-testid=collection-settings]"),
        ("permissions", "/admin/roles/018f0000-0000-7000-8000-00000000000e", "[data-testid=permissions-table]"),
    ] {
        for width in [1440, 390] {
            a.resize(width, 1500).await?;
            a.goto(path).await?;
            a.wait(card).await?;
            a.eval::<bool>(&format!("(document.querySelector('{card}').scrollIntoView(), true)")).await?;
            plain_shot(a, &format!("sidebar-files-{name}-light-{width}")).await?;
        }
    }
    Ok(())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let (one, two) = (place(a).await?, closing(a).await?);
    let crumbs = clean::as_admin(t, NAMES, async |token| {
        let file = stored_picture(t, token, FILE).await?;
        no_breadcrumbs(a, file).await
    })
    .await;
    if !crumbs.is_empty() {
        return Err(crumbs.join("; "));
    }
    let (three, four) = (icons_only(a).await?, settings(a).await?);
    let five = a.at_phone(async || appearance_apart(a, "/admin/content/articles").await).await?;
    pictures(a).await?;
    Ok(format!("{one}; {two}; no page of the files has breadcrumbs; {three}; {four}; {five}"))
}

pub(crate) async fn sidebar_files(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("sidebar-files", true, d),
        Err(e) => r.record("sidebar-files", false, format!("{e} (at {})", a.path().await)),
    }
}
