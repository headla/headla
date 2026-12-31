//! The history of an item the person may only read (issue #545 review), checked by `role-content` (a helper of that step: it has no step
//! of its own; with these checks `role_content.rs` would pass 300 lines). The admin gives `authors/1` two versions (a change and its
//! undo, so the item reads as before) and a draft through the API, so there is a history to leak. The server shows versions, drafts and
//! scheduled changes only to a person who may change the item (`reading` in the revisions service): the author's API calls for them
//! are refused, and the author's page draws no draft notice, no versions, no scheduled changes and none of their buttons, and asks for none of them (issue #1554). The admin
//! opens the compare of a version and finds its table and Restore, so the checks above cannot pass on a page that never draws them.
//! The draft is thrown away and the bio put back at the end, whatever happened, and a clean-up that fails fails the step.

use super::role_content::drawn;
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::json;

/// The item the author may only read.
const ITEM: &str = "/items/authors/1";

/// The bio of the demo author, as the demo seeds it: the change and its undo put it back.
const BIO: &str = "Writes about design systems and type.";

/// Give the item two versions and a draft, as the admin.
pub(super) async fn seed(t: &Target) -> Result<(), String> {
    let admin = t.admin().await;
    let tok = admin.as_deref();
    for bio in ["Writes about design systems, type and colour.", BIO] {
        let r = t.call(Request::new("PATCH", ITEM).token(tok).body(json!({ "bio": bio }))).await;
        if r.status != 200 {
            return Err(format!("the admin's change of {ITEM}: {} {}", r.status, r.text));
        }
    }
    let draft = json!({ "bio": "A draft of a longer bio." });
    let r = t.call(Request::new("PATCH", &format!("{ITEM}/draft")).token(tok).body(draft)).await;
    if r.status != 200 {
        return Err(format!("the admin's draft of {ITEM}: {} {}", r.status, r.text));
    }
    Ok(())
}

/// Put the item back as the demo made it, as the admin: the draft thrown away (none left is fine) and the bio as the demo seeds it (a
/// seed that failed after its first change leaves another). Runs on every path of `role-content`; a failure is reported, never dropped.
pub(super) async fn clean(t: &Target) -> Result<(), String> {
    let admin = t.admin().await;
    let tok = admin.as_deref();
    let r = t.call(Request::new("DELETE", &format!("{ITEM}/draft")).token(tok)).await;
    if r.status != 204 && r.status != 404 {
        return Err(format!("the clean-up could not throw away the draft of {ITEM}: {} {}", r.status, r.text));
    }
    let now = t.call(Request::new("GET", ITEM).token(tok)).await;
    if now.status != 200 {
        return Err(format!("the clean-up could not read {ITEM}: {} {}", now.status, now.text));
    }
    if now.data().get("bio").and_then(|b| b.as_str()) == Some(BIO) {
        return Ok(());
    }
    let r = t.call(Request::new("PATCH", ITEM).token(tok).body(json!({ "bio": BIO }))).await;
    if r.status != 200 {
        return Err(format!("the clean-up could not put back the bio of {ITEM}: {} {}", r.status, r.text));
    }
    Ok(())
}

/// Open the right panel of the item page, if it is closed, and wait for its history.
pub(super) async fn open_panel(a: &Admin) -> Result<(), String> {
    if a.count("[data-testid=aside-item]").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=aside-history]").await?;
    a.settled().await
}

/// The panel's history of the open item says it is not available, and no version or compare can be opened from it: what a person who
/// may only read finds where an editor opens the versions and their compare. It is scrolled into view for the picture of the compare.
pub(super) async fn closed_history(a: &Admin) -> Result<(), String> {
    a.wait("[data-testid=history-closed]").await?;
    let opens = a.count("[data-testid=versions-list] .version-btn").await + a.count("[data-testid=compare]").await;
    if opens != 0 {
        return Err(format!("the author's history offers {opens} versions or compares"));
    }
    let _: bool = a.eval("(() => { document.querySelector('[data-testid=aside-history]').scrollIntoView({ block: 'start' }); return true; })()").await?;
    a.settled().await
}

/// The author's API calls for the history of the item: each is refused.
async fn refused(t: &Target) -> Result<(), String> {
    let author = t.login("author@example.com", crate::password::demo()).await;
    for path in ["revisions", "draft", "schedules"] {
        let r = t.call(Request::new("GET", &format!("{ITEM}/{path}")).token(author.as_deref())).await;
        if r.status == 200 {
            return Err(format!("the author read {ITEM}/{path}: {}", r.text));
        }
    }
    Ok(())
}

/// The paths of the requests this page sent that the server answered with `status`.
pub(super) async fn answered(a: &Admin, status: u16) -> Result<Vec<String>, String> {
    a.eval(&format!(
        "performance.getEntriesByType('resource').filter(e => e.responseStatus === {status}).map(e => new URL(e.name).pathname)"
    ))
    .await
}

/// Opening the item page `path` with its panel sends no request the server refuses (issue #1554): each refusal is a failed authorization in the
/// security log, and a person who only looks at an item has tried nothing they may not do.
pub(super) async fn nothing_refused(a: &Admin, path: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=item-read-only]").await?;
    open_panel(a).await?;
    closed_history(a).await?;
    let refused = answered(a, 403).await?;
    if refused.is_empty() { Ok(()) } else { Err(format!("opening {path}, which the author may only read, sent requests that are refused: {refused:?}")) }
}

/// The author's item with its draft and its versions: nothing of the history shows, and nothing that would change it.
pub(super) async fn check(a: &Admin, t: &Target) -> Result<(), String> {
    refused(t).await?;
    nothing_refused(a, "/admin/content/authors/1").await?;
    let hidden = [
        "draft-notice", "draft-load", "draft-publish", "draft-discard", "aside-versions", "aside-schedules", "schedule-set", "restore-version",
    ];
    let shown = drawn(a, &hidden).await;
    if !shown.is_empty() {
        return Err(format!("the author's item of authors with a draft and versions draws {shown:?}"));
    }
    Ok(())
}

/// The admin's compare of the newest version: its table, Close and Restore.
pub(super) async fn admin_compare(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/authors/1").await?;
    a.wait("[data-testid=draft-notice]").await?;
    open_panel(a).await?;
    a.wait("[data-testid=versions-list] .version-btn").await?;
    a.click("[data-testid=versions-list] .version-btn").await?;
    a.wait("[data-testid=compare-table]").await?;
    let shown = drawn(a, &["compare-table", "compare-close", "restore-version", "draft-publish"]).await;
    if shown != ["compare-table", "compare-close", "restore-version", "draft-publish"] {
        return Err(format!("the admin's item of authors with a draft and versions draws only {shown:?}"));
    }
    // The same measure sees the requests of a person who may change the item, so an empty list of the author's is no blind spot.
    let read = answered(a, 200).await?;
    for part in ["draft", "revisions", "schedules"] {
        if !read.iter().any(|p| p.ends_with(&format!("{ITEM}/{part}"))) {
            return Err(format!("the admin's page did not ask for {ITEM}/{part}: {read:?}"));
        }
    }
    Ok(())
}
