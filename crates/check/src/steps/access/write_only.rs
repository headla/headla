//! A field the person may fill in and change but not read is in the item form (issue #577). The admin adds `articles.reviewer_note`
//! and a role that may read the titles of the articles, create a title and a note, and change the note only; a new person with that role
//! opens a new article. The form shows the title and the note, labelled by name, in one row of the same height, and not the body, which
//! no grant covers. The admin then saves an article with a note; the person opens it, changes its title and saves, and the note keeps its
//! value, read as the admin (issue #589): a save never sends a value the person did not see or touch. Everything made is removed at the
//! end, whatever happened, also when the time limit drops the checks (`wait::then_clean`), and a clean-up that fails fails the step;
//! what a killed run left under the step's fixed names is removed before the seed (issue #729).
//!
//! The closest step is `role-content` (`role_content.rs`), which signs in as the demo roles; it cannot be extended, because no demo role
//! has a column it may write and not read, and with this seed and clean-up it would pass 300 lines.
//!
//! Issue #586: the same person may also read the name of an author (the demo's public grant), create the name and the email, and change
//! the email only (the email is no part of the public grant, so it is not readable). The name is disabled on a saved author and enabled
//! on a new one, the email is enabled in both, and the list has no column for the email (the column menu names the name, not the email).
//!
//! With `HEADLA_CHECK_SHOTS` set it takes the new article of that person, light, at 1440 and 390 px.

use crate::clean::{self, Names};
use crate::driver::{noted, Admin};
use crate::target::{Request, Target};
use super::write_only_rights::rights;
use serde_json::json;
use std::cell::RefCell;

// The step this file defines: it opens its own browser, so no list names it (issue #295).
crate::steps::auto_step!("write-only-field", 94, |c, r| {
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(180);
    let made = RefCell::new(Made::default());
    match crate::wait::then_clean(limit, run(c.target, c.base, &made), clean(c.target, &made)).await {
        Ok(d) => r.record_timed("write-only-field", true, d, began.elapsed()),
        Err(e) => r.record_timed("write-only-field", false, e, began.elapsed()),
    }
});

/// The column the person may write and not read.
const FIELD: &str = "reviewer_note";
const EMAIL: &str = "note-writer@example.com";
const PASSWORD: &str = "a writer of notes 6614";

/// The note the admin saves on the article, which the person never sees.
const NOTE: &str = "Kept by the reviewer";

/// The name of the role the step makes.
const ROLE: &str = "Note writers";

/// What the step makes under fixed names: a run killed half-way may have left any of it.
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    fields: &[("articles", FIELD)],
    ..Names::NONE
};

/// What the step made: the note, the role, the person and the article, by id (empty: not made).
#[derive(Default)]
struct Made {
    /// The note field of the articles was added.
    field: bool,
    role: String,
    user: String,
    article: String,
    /// The id of an author of the demo, which the person opens (read in the seed).
    author: String,
}

/// One call as the admin that has to answer 200; the data of its answer.
async fn admin_call(t: &Target, admin: Option<&str>, (method, path): (&'static str, &str), body: serde_json::Value) -> Result<serde_json::Value, String> {
    let r = t.call(Request::new(method, path).token(admin).body(body)).await;
    if r.status != 200 {
        return Err(format!("{method} {path}: {} {}", r.status, r.text));
    }
    Ok(r.data().clone())
}

/// The note, the role with its grants and the person, as the admin, after what an earlier run left is removed; what was made so far
/// is kept in `made` for the clean-up.
async fn seed(t: &Target, admin: Option<&str>, made: &RefCell<Made>) -> Result<(), String> {
    clean::leftovers(t, admin.ok_or("the admin could not sign in to the API")?, NAMES).await?;
    admin_call(t, admin, ("POST", "/fields/articles"), json!({"field": FIELD, "type": "string"})).await?;
    made.borrow_mut().field = true;
    let role = admin_call(t, admin, ("POST", "/roles"), json!({"name": ROLE})).await?;
    let role = role["id"].as_str().unwrap_or_default().to_string();
    made.borrow_mut().role = role.clone();
    for (privilege, columns) in [("select", json!(["id", "title"])), ("insert", json!(["title", FIELD])), ("update", json!(["title", FIELD]))] {
        let grant = json!({"role": role, "collection": "articles", "privilege": privilege, "columns": columns});
        admin_call(t, admin, ("POST", "/permissions"), grant).await?;
    }
    for (privilege, columns) in [("insert", json!(["name", "email"])), ("update", json!(["email"]))] {
        let grant = json!({"role": role, "collection": "authors", "privilege": privilege, "columns": columns});
        admin_call(t, admin, ("POST", "/permissions"), grant).await?;
    }
    let person = json!({"email": EMAIL, "password": PASSWORD, "roles": [role]});
    let user = admin_call(t, admin, ("POST", "/users"), person).await?;
    made.borrow_mut().user = user["id"].as_str().unwrap_or_default().to_string();
    let article = json!({"title": "A reviewed article", "status": "draft", FIELD: NOTE});
    let article = admin_call(t, admin, ("POST", "/items/articles"), article).await?;
    made.borrow_mut().article = article["id"].as_i64().map(|id| id.to_string()).unwrap_or_default();
    let authors = admin_call(t, admin, ("GET", "/items/authors?limit=1"), json!(null)).await?;
    made.borrow_mut().author = key_text(&authors[0]["id"]).ok_or("the demo has no author to open")?;
    Ok(())
}

/// An id of an item as text, whether the API sends it as a number or a string.
fn key_text(id: &serde_json::Value) -> Option<String> {
    id.as_i64().map(|n| n.to_string()).or_else(|| id.as_str().map(str::to_string))
}

/// Remove the article, the person, the role and the note, as the admin; a part that was never made is skipped, and every failure is
/// reported.
async fn clean(t: &Target, made: &RefCell<Made>) -> Result<(), String> {
    let made = made.take();
    let parts = [
        ("/items/articles/", &made.article),
        ("/users/", &made.user),
        ("/roles/", &made.role),
    ];
    let mut paths: Vec<String> = parts.iter().filter(|(_, id)| !id.is_empty()).map(|(base, id)| format!("{base}{id}")).collect();
    if made.field {
        paths.push(format!("/fields/articles/{FIELD}"));
    }
    if paths.is_empty() {
        return Ok(());
    }
    let admin = t.admin_token().await?;
    clean::remove(t, &admin, paths).await
}

/// The fields of the form by key, the label of the note, and what is wrong with the row of the title and the note: the two input
/// boxes have one height and one top, and the focus ring of the focused box is drawn inside it, so it looks no bigger than its
/// neighbour (review of #555); the card of the form ends where the header with Cancel and Save ends (issue #1169).
const FORM: &str = "(() => { const box = (k) => document.querySelector(`[data-testid=field-box-${k}]`); const keys = [...document.querySelectorAll('fieldset.item-card [data-testid^=field-box-]')].map((e) => e.dataset.testid.slice(10)); const note = box('reviewer_note'), title = box('title'); const input = (b) => b?.querySelector('input, textarea')?.getBoundingClientRect(); const a = input(title), b = input(note); const row = !a || !b ? 'an input is missing' : Math.abs(a.height - b.height) > 1 || (window.innerWidth > 700 && Math.abs(a.top - b.top) > 1) ? `title ${Math.round(a.top)}+${Math.round(a.height)}, note ${Math.round(b.top)}+${Math.round(b.height)}` : ''; const f = document.activeElement, fs = f && f.matches('input, textarea') ? getComputedStyle(f) : null; const ring = fs && fs.outlineStyle !== 'none' && parseFloat(fs.outlineOffset) + parseFloat(fs.outlineWidth) > 0 ? `the focus ring of ${f.dataset.testid} stands ${parseFloat(fs.outlineOffset) + parseFloat(fs.outlineWidth)}px outside its box` : ''; const head = document.querySelector('.page-head.sticky')?.getBoundingClientRect(), card = document.querySelector('fieldset.item-card')?.getBoundingClientRect(); const wide = head && card && Math.abs(head.right - card.right) > 2 ? `the form card ends at ${Math.round(card.right)} px, the header with Cancel and Save at ${Math.round(head.right)} px` : ''; return { keys, label: note?.querySelector('label')?.textContent.trim() ?? '', hint: note?.querySelector('input, textarea')?.placeholder ?? '', row: row || ring || wide }; })()";

#[derive(serde::Deserialize)]
struct FormLook {
    keys: Vec<String>,
    label: String,
    hint: String,
    row: String,
}

/// The new article of the person, at each width, with its picture.
async fn form(a: &Admin) -> Result<(), String> {
    a.set_media(false, true).await?;
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.goto("/admin/content/articles/new").await?;
        a.wait(&format!("[data-testid=field-box-{FIELD}]")).await?;
        a.mouse_away().await?;
        a.settled().await?;
        let look: FormLook = a.eval(FORM).await?;
        if look.keys != ["title", FIELD] || !look.label.starts_with("Reviewer note") || !look.row.is_empty() || look.hint.is_empty() || look.hint.ends_with('.') {
            return Err(format!("the new article at {w} px shows {:?}, the note labelled {:?} with the hint {:?}; {}", look.keys, look.label, look.hint, look.row));
        }
        if let Some(file) = crate::env::review_shot(&format!("write-only-new-light-{w}")) {
            a.screenshot(&file).await?;
        }
    }
    Ok(())
}

/// The person changes the title of the saved article and saves it (issue #589); the form had the note empty, and the save left it out.
/// Gives what the save menu needed to open (issue #556).
async fn save_title(a: &Admin, article: &str) -> Result<String, String> {
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/content/articles/{article}")).await?;
    a.wait(&format!("[data-testid=field-box-{FIELD}]")).await?;
    a.wait_until("the title", "(document.querySelector('[data-testid=field-title]')?.value ?? '') === 'A reviewed article'").await?;
    a.type_into("[data-testid=field-title]", " v2").await?;
    let menu = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-stay]").await?;
    a.wait_toast("Article saved").await?;
    Ok(menu)
}

/// The title and the note of the article, read as the admin: the new title, and the note as the admin saved it.
async fn kept(t: &Target, admin: Option<&str>, article: &str) -> Result<(), String> {
    let path = format!("/items/articles/{article}?fields=title,{FIELD}");
    let r = t.call(Request::new("GET", &path).token(admin)).await;
    let held = r.data();
    if r.status != 200 || held["title"] != "A reviewed article v2" || held[FIELD] != NOTE {
        return Err(format!("after the person saved the title, the article holds {held}"));
    }
    Ok(())
}

/// Sign in as the new person, check the form and save the title, and close the browser whatever happened; what the save menu needed.
async fn person(base: &str, article: &str, author: &str) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let checked = match a.goto("/admin/").await {
        Ok(()) => match a.sign_in(EMAIL, PASSWORD).await {
            Ok(()) => match form(&a).await {
                Ok(()) => match save_title(&a, article).await {
                    Ok(menu) => rights(&a, author).await.map(|()| menu),
                    e => e,
                },
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    };
    a.close().await;
    checked
}

/// The timed part: the seed, the person's checks in the browser and the note read back as the admin; `made` keeps what the seed made.
async fn run(t: &Target, base: &str, made: &RefCell<Made>) -> Result<String, String> {
    let admin = t.admin().await;
    let admin = admin.as_deref();
    seed(t, admin, made).await?;
    let (article, author) = (made.borrow().article.clone(), made.borrow().author.clone());
    let menu = person(base, &article, &author).await?;
    kept(t, admin, &article).await?;
    Ok(format!("a person who may create and change the reviewer note of the articles and not read it finds it in the new article, labelled, beside the title at the same height, and not the body, and the form and the list follow its rights to read, create and change; a save of the title of an article left its note as the admin saved it{}", noted(&[menu])))
}
