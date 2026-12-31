//! An item that a save closes to the person who saved it (issue #1554). The step makes a role that may read, add and change authors, and a
//! row policy that lets a change through only while the author has another name than `CLOSED`; the check of the policy lets any name be
//! saved. With "Save and stay" the person then closes the item they are on in both ways a save can: an author that exists gets that
//! name, and a new author is made with it. After each the page and its panel read the rights anew before they ask for the draft, the versions
//! or the scheduled changes, so none of the three is asked for, no request is refused, and the page shows the read-only notice and no Save.
//! A save that leaves the author open comes first: after it the page does ask for all three, so the checks cannot pass on a page that
//! never asks again. With `HEADLA_CHECK_SHOTS` set it takes the page that the save closed, light, at 1440 and 390 px.
//!
//! The closest step is `role-content-single` (`role_content_single.rs`), which opens an item that is closed already; it cannot be
//! extended, because its one item can be neither made nor closed by a save of the person, who may change only the site settings there. What the step
//! makes is removed at the end and before it starts, so a killed run fails no later one.

use super::based_on::expect;
use super::role_content::{drawn, WRITES};
use super::role_content_history::{answered, open_panel};
use super::role_content_rows::pictures;
use super::role_content_single::timed;
use crate::clean::Names;
use crate::driver::Admin;
use crate::steps::auth::accounts::{make_user, PASSWORD};
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("role-content-saved", 94, |c, r| {
    let began = std::time::Instant::now();
    let done = run(c.target, c.base).await;
    let passed = done.is_ok();
    r.record_timed("role-content-saved", passed, done.unwrap_or_else(|e| e), began.elapsed());
});

const PASSED: &str = "after Save and stay closes an author to the person, one that exists or a new one, the page asks for no draft, versions or scheduled changes, no request is refused and the page is read-only; after a save that leaves it open it asks for all three";
const EMAIL: &str = "authors-writer@example.com";
const ROLE: &str = "Authors writers";
/// The author as made, and the name that closes an author to the role.
const OPEN: &str = "Open writer";
const CLOSED: &str = "Closed writer";
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    ..Names::NONE
};
/// What the server shows only to a person who may change the item.
const PARTS: [&str; 3] = ["draft", "revisions", "schedules"];
const NAME: &str = "[data-testid=field-name]";

/// The checks, with the authors of this step removed before and after them, whatever happened.
async fn run(t: &Target, base: &str) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let before = no_authors(t, &admin).await;
    let done = timed(t, &admin, NAMES, checks(t, base, &admin)).await;
    let after = no_authors(t, &admin).await;
    let fails: Vec<String> = [before, done, after].into_iter().filter_map(Result::err).collect();
    if fails.is_empty() { Ok(PASSED.into()) } else { Err(fails.join("; ")) }
}

/// Remove the authors with the names of this step.
async fn no_authors(t: &Target, admin: &str) -> Result<(), String> {
    for name in [OPEN, CLOSED] {
        let path = format!("/items/authors?fields=id&filter[name][_eq]={name}");
        let found = expect(t, admin, ("GET", &path, Value::Null), 200).await?;
        for row in found.as_array().into_iter().flatten() {
            expect(t, admin, ("DELETE", &format!("/items/authors/{}", row["id"]), Value::Null), 204).await?;
        }
    }
    Ok(())
}

/// The role with its row policy, a person of it, and an open author; the address of the author in the API.
async fn seed(t: &Target, admin: &str) -> Result<String, String> {
    let role = expect(t, admin, ("POST", "/roles", json!({"name": ROLE})), 200).await?;
    let role = role["id"].as_str().ok_or("the new role has no id")?;
    for privilege in ["select", "insert", "update"] {
        let grant = json!({"role": role, "collection": "authors", "privilege": privilege});
        expect(t, admin, ("POST", "/permissions", grant), 200).await?;
    }
    let policy = json!({"role": role, "collection": "authors", "privilege": "update", "name": "Not the closed one",
        "using": {"name": {"_neq": CLOSED}}, "check": {"id": {"_gt": 0}}});
    expect(t, admin, ("POST", "/policies", policy), 200).await?;
    make_user(t, admin, EMAIL, &[role]).await?;
    let author = expect(t, admin, ("POST", "/items/authors", json!({"name": OPEN})), 200).await?;
    Ok(format!("/items/authors/{}", author["id"]))
}

/// "Save and stay", with the list of the requests of the page started anew just before it, until `said` is shown.
async fn save_and_stay(a: &Admin, said: &str) -> Result<(), String> {
    a.eval::<bool>("(performance.clearResourceTimings(), performance.setResourceTimingBufferSize(1000), true)").await?;
    a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-stay]").await?;
    a.wait_toast(said).await
}

/// The parts of the history of an item that the page asked for since the last save, whatever the answer was.
async fn asked(a: &Admin) -> Result<Vec<String>, String> {
    let all: Vec<String> = a.eval("performance.getEntriesByType('resource').map(e => new URL(e.name).pathname)").await?;
    Ok(all.into_iter().filter(|p| PARTS.iter().any(|part| p.ends_with(&format!("/{part}")))).collect())
}

/// Since the last save the page asked for no part of the history and nothing it asked for was refused.
async fn nothing_asked(a: &Admin, how: &str) -> Result<(), String> {
    let (asked, refused) = (asked(a).await?, answered(a, 403).await?);
    if asked.is_empty() && refused.is_empty() {
        return Ok(());
    }
    Err(format!("after {how} with a name that closes it the page asked for {asked:?}; refused: {refused:?}"))
}

/// The page after a save that closed its item: at once and when it has the new rights, nothing of the history is asked for, and it is read-only.
async fn closed(a: &Admin, how: &str) -> Result<(), String> {
    a.settled().await?;
    nothing_asked(a, how).await?;
    a.wait("[data-testid=item-read-only]").await?;
    open_panel(a).await?;
    a.wait_until("the panel without the versions", "!document.querySelector('[data-testid=aside-versions], [data-testid=aside-schedules]')").await?;
    a.settled().await?;
    nothing_asked(a, how).await?;
    let shown = drawn(a, &WRITES).await;
    if shown.is_empty() { Ok(()) } else { Err(format!("after {how} the closed author draws {shown:?}")) }
}

/// The author that exists: a save that leaves it open asks for its history again, and the save that closes it does not.
async fn existing(a: &Admin, item: &str) -> Result<(), String> {
    a.goto(&item.replace("/items/", "/admin/content/")).await?;
    a.wait(NAME).await?;
    open_panel(a).await?;
    a.wait("[data-testid=aside-schedules]").await?;
    a.type_into("[data-testid=field-bio]", "Writes").await?;
    save_and_stay(a, "Author saved").await?;
    for part in PARTS {
        let read = format!("performance.getEntriesByType('resource').some(e => e.responseStatus === 200 && new URL(e.name).pathname.endsWith('{item}/{part}'))");
        a.wait_until(&format!("the {part} after a save that leaves the author open"), &read).await?;
    }
    a.settled().await?;
    a.set_value(NAME, CLOSED).await?;
    save_and_stay(a, "Author saved").await?;
    // The message of the save before may still be there: the same words are one card, not two (issue #1740).
    let cards = a.count("[data-testid=toast]").await;
    if cards > 1 {
        return Err(format!("two saves show {cards} messages with the same words"));
    }
    closed(a, "the save of an author").await
}

/// A new author, made with the name that closes it.
async fn new(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/authors/new").await?;
    a.wait(NAME).await?;
    a.set_value(NAME, CLOSED).await?;
    save_and_stay(a, "Author created").await?;
    a.wait_until("the address of the new author", "/\\/admin\\/content\\/authors\\/\\d+$/.test(location.pathname)").await?;
    closed(a, "the making of an author").await
}

async fn checks(t: &Target, base: &str, admin: &str) -> Result<(), String> {
    let item = seed(t, admin).await?;
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in(EMAIL, PASSWORD).await?;
        // Both are run, so the report names each way of saving that fails.
        let first = existing(&a, &item).await;
        if first.is_ok() {
            pictures(&a, "author-closed-by-save", None).await?;
            a.resize(1440, 900).await?;
        }
        let fails: Vec<String> = [first, new(&a).await].into_iter().filter_map(Result::err).collect();
        if fails.is_empty() { Ok(()) } else { Err(fails.join("; ")) }
    }
    .await;
    a.close().await;
    result
}
