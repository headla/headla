//! The sidebar (issues #280, #313 and #343): Content (the collections, with the folders a project makes) under a heading that closes and opens it,
//! Users and Activity, and one entry, Settings, for the pages that set the project up, which the Settings hub lists.
//!
//! * **structure**: the sidebar has the one group, Content, then Users, Activity and the Settings entry (no note about the REST API, no setup page
//!   of its own);
//! * **keyboard**: Tab reaches the heading, Enter and Space close and open it, and Tab skips what a closed group hides;
//! * **remembered**: a closed group stays closed after a refresh, and going to a page of the group opens it;
//! * **icons only**: the collapsed sidebar has no headings and still shows every page and the Settings entry;
//! * **folders and order**: the model settings give a collection a place and a folder, and the sidebar follows.

use crate::driver::Admin;
use crate::report::Report;

crate::steps::auto_step!("sidebar-groups", 91, |c, r| {
    if let Some(admin) = c.admin {
        sidebar_groups(admin, r).await;
    }
});

/// The groups that are children of the sidebar, in the order they are drawn.
const ORDER: &str = "[...document.querySelectorAll('.navbar > .nav-group')].map(g => g.dataset.testid.replace('nav-group-', '')).join(',')";

fn head(id: &str) -> String {
    format!("[data-testid='nav-toggle-{id}']")
}

/// Is the thing drawn (a closed group is `hidden`, so its links are not)?
fn shown(selector: &str) -> String {
    format!("(() => {{ const e = document.querySelector(\"{selector}\"); return !!e && e.getClientRects().length > 0; }})()")
}

fn expanded(id: &str) -> String {
    format!(
        "document.querySelector(\"{}\")?.getAttribute('aria-expanded')",
        head(id)
    )
}

/// What has the focus: its test id.
const FOCUS: &str = "document.activeElement?.dataset?.testid || ''";

async fn focus(a: &Admin, id: &str) -> Result<(), String> {
    a.wait(&head(id)).await?;
    a.eval::<bool>(&format!(
        "(document.querySelector(\"{}\").focus(), true)",
        head(id)
    ))
    .await
    .map(|_| ())
}

async fn expect(a: &Admin, id: &str, open: bool, what: &str) -> Result<(), String> {
    a.wait_until(what, &format!("{} === '{open}'", expanded(id)))
        .await
}

async fn start(a: &Admin, path: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=app-navbar] .nav-group-head").await?;
    a.wait("[data-testid=nav-articles]").await
}

/// The sidebar has Content, Users and Activity and the Settings entry, and nothing else of management or the API address (issue #343).
async fn structure(a: &Admin) -> Result<String, String> {
    start(a, "/admin/content/articles").await?;
    let order: String = a.eval(ORDER).await?;
    // Issue #360: the pages of daily work have a heading of their own (Manage); issue #1847: Files has one between Content and Manage.
    if order != "content,files,main" {
        return Err(format!("the groups of the sidebar are: {order}"));
    }
    let outside: bool = a
        .eval("!!document.querySelector(\"[data-testid='nav-group-content'] [data-testid='nav-articles']\") && !!document.querySelector('.navbar > a[data-testid=nav-hub]') \
               && !!document.querySelector(\"[data-testid='nav-group-main'] > .nav-group-items > [data-testid=nav-daily] > [data-testid=nav-users] + [data-testid=nav-activity]\")")
        .await?;
    if !outside {
        return Err("the collections are not in Content, or Users, Activity and the Settings entry are not in the sidebar".into());
    }
    let managing: usize = a
        .eval("['nav-model', 'nav-roles', 'nav-tokens', 'nav-webhooks', 'nav-jobs', 'nav-settings'].filter(t => !!document.querySelector('.navbar [data-testid=' + t + ']')).length")
        .await?;
    let note: String = a.text("[data-testid=app-navbar]").await?;
    if managing != 0 || note.contains("REST API") || a.count(".nav-footer").await != 0 {
        return Err(format!(
            "the sidebar has {managing} setup pages and says {note:?}"
        ));
    }
    Ok("the sidebar has Content, Users, Activity and one Settings entry, no setup page and no note about the REST API".into())
}

/// Enter and Space close and open Content; Tab goes into it, and skips it when it is closed.
async fn keyboard(a: &Admin) -> Result<String, String> {
    start(a, "/admin/users").await?;
    focus(a, "content").await?;
    a.press("Enter").await?;
    expect(a, "content", false, "Enter to close Content").await?;
    if a.eval::<bool>(&shown("[data-testid='nav-articles']")).await? {
        return Err("Content is closed but Articles is still drawn".into());
    }
    a.press("Tab").await?;
    let past: String = a.eval(FOCUS).await?;
    // Issue #1847: the next heading is Files (a section of its own, then Manage), so Tab past a closed Content goes to its toggle.
    if past != "nav-toggle-files" {
        return Err(format!("Tab past a closed Content went to {past:?}"));
    }
    focus(a, "content").await?;
    a.press("Space").await?;
    expect(a, "content", true, "Space to open Content").await?;
    a.press("Tab").await?;
    let into: String = a.eval(FOCUS).await?;
    if !into.starts_with("nav-") || ["nav-hub", "nav-users", "nav-activity"].contains(&into.as_str()) {
        return Err(format!("Tab from the Content heading went to {into:?}"));
    }
    Ok("Enter and Space close and open the Content heading, Tab goes from it into its pages and skips them when it is closed".into())
}

/// A closed group stays closed after a refresh, also on a page outside Content; going to one of its pages opens it.
async fn remembered(a: &Admin) -> Result<String, String> {
    start(a, "/admin/content/articles").await?;
    a.click(&head("content")).await?;
    expect(a, "content", false, "Content to close").await?;
    a.goto("/admin/users").await?;
    a.wait(&head("content")).await?;
    expect(a, "content", false, "Content to stay closed after a refresh, on the Users page").await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=nav-articles]").await?;
    expect(a, "content", true, "the page's own group to open").await?;
    if !a.eval::<bool>(&shown("[data-testid='nav-articles']")).await? {
        return Err("Articles is open but not drawn".into());
    }
    Ok("a closed group stayed closed after a refresh, and the group of the page that is open opened".into())
}

/// Collapsed to icons: no headings, every page shown, even from a closed group.
async fn icons_only(a: &Admin) -> Result<String, String> {
    start(a, "/admin/content/articles").await?;
    a.click(&head("content")).await?;
    expect(a, "content", false, "Content to close").await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until(
        "the sidebar to collapse",
        "document.querySelector('[data-testid=app-navbar]').getBoundingClientRect().width < 100",
    )
    .await?;
    let headings: bool = a
        .eval("[...document.querySelectorAll('.nav-group-head')].every(h => h.getClientRects().length === 0)")
        .await?;
    let users = a.eval::<bool>(&shown("[data-testid='nav-articles']")).await?
        && a.eval::<bool>(&shown("[data-testid='nav-hub']")).await?;
    a.click("[data-testid=toggle-nav]").await?;
    a.wait_until(
        "the sidebar to expand",
        "document.querySelector('[data-testid=app-navbar]').getBoundingClientRect().width > 200",
    )
    .await?;
    a.click(&head("content")).await?;
    expect(a, "content", true, "Content to open again").await?;
    if !headings || !users {
        return Err(format!(
            "icons only: headings hidden {headings}, Articles and Settings shown {users}"
        ));
    }
    Ok(
        "collapsed to icons there are no headings and the pages of a closed group, and the Settings entry, are all there"
            .into(),
    )
}

/// Save the sidebar settings of Articles on its model page.
async fn settings(a: &Admin, group: &str, sort: &str) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=collection-sort]").await?;
    a.set_value("[data-testid=collection-group]", group).await?;
    a.set_value("[data-testid=collection-sort]", sort).await?;
    a.click("[data-testid=collection-settings-save]").await?;
    a.wait_toast("Collection settings saved").await
}

/// The place and the folder of the model settings: Articles last, then in a folder of its own, then back as it was.
async fn folders(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=collection-sort]").await?;
    let was: String = a
        .eval("document.querySelector('[data-testid=collection-sort]').value")
        .await?;
    settings(a, "", "500").await?;
    start(a, "/admin/content/articles").await?;
    let last: String = a.eval("(() => { const l = document.querySelectorAll(\"[data-testid='nav-group-content'] > .nav-group-items > .nav-link\"); return l[l.length - 1]?.dataset.testid || ''; })()").await?;
    settings(a, "Writing", &was).await?;
    start(a, "/admin/content/articles").await?;
    let folder = "[data-testid='nav-group-content'] [data-testid='nav-group-folder:Writing'] [data-testid='nav-articles']";
    a.wait_until("the folder with Articles", &shown(folder))
        .await?;
    a.click(&head("folder:Writing")).await?;
    expect(a, "folder:Writing", false, "the folder to close").await?;
    let hidden = !a.eval::<bool>(&shown(folder)).await?;
    a.click(&head("folder:Writing")).await?;
    expect(a, "folder:Writing", true, "the folder to open").await?;
    settings(a, "", &was).await?;
    start(a, "/admin/content/articles").await?;
    let left = a.count("[data-testid='nav-group-folder:Writing']").await;
    if last != "nav-articles" || !hidden || left != 0 {
        return Err(format!(
            "last link {last:?}, folder closes {hidden}, folders left {left}"
        ));
    }
    Ok("a place of 500 puts Articles last, a folder name makes a folder that closes and opens, and an empty one takes it out again".into())
}

async fn run(a: &Admin) -> Result<String, String> {
    let structure = structure(a).await?;
    let keys = keyboard(a).await?;
    let kept = remembered(a).await?;
    let icons = icons_only(a).await?;
    let settings = folders(a).await?;
    Ok(format!("{structure}; {keys}; {kept}; {icons}; {settings}"))
}

pub(crate) async fn sidebar_groups(a: &Admin, r: &mut Report) {
    match run(a).await {
        Ok(d) => r.record("sidebar-groups", true, d),
        Err(e) => r.record(
            "sidebar-groups",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
