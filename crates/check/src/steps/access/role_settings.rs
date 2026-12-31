//! The settings pages show only what the person may change (issue #546). The closest step is `role-content` (`role_content.rs`), which
//! checks the content pages for a person who may only read; it signs in as the demo people, none of whom may read roles, users, API
//! tokens or the data model, and it is near 300 lines, so this is a file of its own that reuses its way of signing in.
//!
//! The admin makes a role "Settings reader" that may see (`select`) roles, users, API tokens, the data model and the articles (whose
//! model page it opens) and nothing more, and a person who holds it. That person opens each page (`role_settings_pages.rs`): every
//! tab still switches and shows its part, and no
//! control that changes anything is drawn or can be used: no New, no Save, no Delete, no selection, no menu entry that changes, every
//! field of a form disabled, and a short notice says the page is read-only. The admin then finds those controls on the same pages, so
//! the checks cannot pass on a page that hides everything. The role, the person and the token are removed again on every path, also when the
//! 300 s limit drops the checks: the clean-up runs after the timed part (`wait::then_clean`), and the browser closes when it is dropped.
//! What a killed run left under the step's fixed names is removed before the seed (issue #729), so it cannot fail the runs after it.
//! The reader also opens a collection of the step's own with an index on two fields, so the check that no index Delete is drawn
//! has a row it could be drawn on.

use crate::clean::{self, Names};
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;
use std::cell::Cell;

/// The step this file defines: it opens its own browsers, so no list names it (issue #295).
pub const AUTO: &[crate::steps::Auto] = &[crate::steps::Auto {
    info: crate::steps::StepInfo::new("role-settings", 95),
    run: begin,
}];

fn begin<'a>(c: crate::steps::Ctx<'a>, r: &'a mut Report) -> crate::steps::Done<'a> {
    Box::pin(async move {
        let began = std::time::Instant::now();
        let limit = std::time::Duration::from_secs(300);
        // The clean-up stands outside the timed part, so a timeout that drops `run` still removes the role and its user.
        let made = Made::default();
        match crate::wait::then_clean(limit, run(c.target, c.base, &made), clean(c.target, &made)).await {
            Ok(d) => r.record_timed("role-settings", true, d, began.elapsed()),
            Err(e) => r.record_timed("role-settings", false, e, began.elapsed()),
        }
    })
}

/// The email of the person who may only read the settings pages.
pub(super) const READER: &str = "settings-reader@example.com";

/// The collection the step makes, with an index on two fields, whose model page the reader opens.
pub(super) const NOTES: &str = "settings_reader_notes";

/// What the role may see, and nothing else: the four settings resources, and the articles and the step's notes, since the data model
/// lists only the collections a person may read, so a model page needs both.
const SEEN: [&str; 6] = ["headla:roles", "headla:users", "headla:tokens", "headla:schema", "articles", NOTES];

/// What the step makes under fixed names: a run killed half-way may have left any of it.
const NAMES: Names<'static> = Names {
    users: &[READER],
    roles: &[ROLE],
    tokens: &[TOKEN],
    collections: &[NOTES],
    ..Names::NONE
};

/// The name of the role the step makes.
const ROLE: &str = "Settings reader";

/// The path that removes the step's collection, with its index.
const NOTES_PATH: &str = "/collections/settings_reader_notes";

/// What the step made: the role, the person and an API token, each once it exists. The cells are shared by the timed checks, which
/// fill them, and the clean-up, which empties them after the checks finished or were dropped.
#[derive(Default)]
struct Made {
    role: Cell<Option<String>>,
    user: Cell<Option<String>>,
    token: Cell<Option<String>>,
    /// The collection of notes, once it was made.
    notes: Cell<bool>,
}

/// The name of the API token the step makes, so the tokens table has a row: on an empty table no selection is drawn, and the reader's
/// check that there is none could not fail.
const TOKEN: &str = "Reader check";

/// An admin token for the API, or why there is none.
async fn admin(t: &Target) -> Result<String, String> {
    t.login("admin@example.com", crate::password::demo()).await.ok_or_else(|| "the admin could not sign in to the API".to_string())
}

/// The step's collection, with a title and a status, and an index on both, as the admin.
async fn notes(t: &Target, tok: &str) -> Result<(), String> {
    let fields = json!([{"field": "title", "type": "string"}, {"field": "status", "type": "string"}]);
    let made = t.call(Request::new("POST", "/collections").token(Some(tok)).body(json!({"collection": NOTES, "fields": fields}))).await;
    if made.status >= 300 {
        return Err(format!("the collection {NOTES}: {} {}", made.status, made.text));
    }
    let index = t.call(Request::new("POST", &format!("/indexes/{NOTES}")).token(Some(tok)).body(json!({"fields": ["status", "title"]}))).await;
    if index.status >= 300 {
        return Err(format!("the index of {NOTES}: {} {}", index.status, index.text));
    }
    Ok(())
}

/// Remove what an earlier run left, then make the collection, the role, its grants of `select` and the person who holds it, as the
/// admin. What was made is kept in `made`, so the clean-up removes it also when a later part fails.
async fn seed(t: &Target, made: &Made) -> Result<(), String> {
    let tok = admin(t).await?;
    clean::leftovers(t, &tok, NAMES).await?;
    notes(t, &tok).await?;
    made.notes.set(true);
    let role = t.call(Request::new("POST", "/roles").token(Some(&tok)).body(json!({"name": ROLE, "description": "Can read the settings pages, but not change them"}))).await;
    let id = role.data()["id"].as_str().map(String::from).ok_or_else(|| format!("the role: {} {}", role.status, role.text))?;
    made.role.set(Some(id.clone()));
    for on in SEEN {
        let grant = json!({"role": id, "collection": on, "privilege": "select", "effect": "allow"});
        let r = t.call(Request::new("POST", "/permissions").token(Some(&tok)).body(grant)).await;
        if r.status >= 300 {
            return Err(format!("the grant to see {on}: {} {}", r.status, r.text));
        }
    }
    made.user.set(Some(crate::steps::auth::accounts::make_user(t, &tok, READER, &[&id]).await?));
    Ok(())
}

/// Make an API token for the demo role Editor, as the admin, and keep its id in `made`.
async fn seed_token(t: &Target, editor: &str, made: &Made) -> Result<(), String> {
    let tok = admin(t).await?;
    let r = t.call(Request::new("POST", "/tokens").token(Some(&tok)).body(json!({"name": TOKEN, "role": editor}))).await;
    made.token.set(Some(r.data()["id"].as_str().map(String::from).ok_or_else(|| format!("the API token: {}", r.status))?));
    Ok(())
}

/// The id of the demo role Editor (a role's page opens by its id), as the admin reads it.
async fn editor_id(t: &Target) -> Result<String, String> {
    let tok = admin(t).await?;
    let roles = t.call(Request::new("GET", "/roles").token(Some(&tok))).await;
    roles
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["key"].as_str() == Some("editor"))
        .and_then(|r| r["id"].as_str().map(String::from))
        .ok_or_else(|| format!("the role Editor is not in the list: {} {}", roles.status, roles.text))
}

/// Remove the API token, the person, the role and the collection, as the admin; every failure is reported, never dropped.
async fn clean(t: &Target, made: &Made) -> Result<(), String> {
    let paths = [
        made.token.take().map(|k| format!("/tokens/{k}")),
        made.user.take().map(|u| format!("/users/{u}")),
        made.role.take().map(|r| format!("/roles/{r}")),
        made.notes.take().then(|| NOTES_PATH.to_string()),
    ];
    let tok = admin(t).await?;
    clean::remove(t, &tok, paths.into_iter().flatten().collect()).await
}

/// The reader's checks and pictures, then the admin's: each only when the one before passed. Gives what the reader's model menu
/// needed to open (issue #556).
async fn people(base: &str, editor: &str) -> Result<String, String> {
    let a = crate::driver::Admin::open_sized(base, 1440, 900, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in(READER, crate::steps::auth::accounts::PASSWORD).await?;
        // The reader may see users, so Users is in the sidebar once the abilities are read.
        a.wait(".navbar [data-testid=nav-users]").await?;
        a.settled().await?;
        let menu = super::role_settings_pages::reader(&a, editor).await?;
        super::role_settings_pages::pictures(&a, editor).await?;
        Ok::<String, String>(menu)
    }
    .await;
    a.close().await;
    let menu = result?;
    let a = super::role_areas::sign_in(base, "admin").await?;
    let result = super::role_settings_pages::admin(&a, editor).await;
    a.close().await;
    result.map(|()| menu)
}

/// The timed part: seed what the checks need, keeping each made thing in `made` at once, then check both people.
async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    seed(t, made).await?;
    let editor = editor_id(t).await?;
    seed_token(t, &editor, made).await?;
    let menu = people(base, &editor).await?;
    Ok(format!("a person who may only see roles, users, API tokens and the data model switches every tab of a role and of a user and reads each page with its read-only notice; no New, Save, Delete, selection, changing menu entry, rename or enabled field is there; the admin finds them on the same pages{}", crate::driver::noted(&[menu])))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of `list` (a GET as the admin) that `key` holds.
    async fn listed(t: &Target, tok: &str, list: &str, key: &str) -> Vec<String> {
        let r = t.call(Request::new("GET", list).token(Some(tok))).await;
        r.data().as_array().into_iter().flatten().filter_map(|row| row[key].as_str().map(String::from)).collect()
    }

    /// Run the whole step (`begin`: the seed, both browsers, every check and the clean-up) once and assert that it passed.
    async fn passes(t: &Target, base: &str, which: &str) {
        let mut report = Report::default();
        begin(crate::steps::Ctx { admin: None, target: t, base }, &mut report).await;
        let step = report.steps.iter().find(|s| s.name == "role-settings").expect("the step is in the report");
        assert!(step.passed, "the {which} run after a killed one: {}", step.detail);
    }

    // The closest test is `the_files_step_passes_on_a_fresh_server_and_leaves_no_collection_behind` (`files/api.rs`); it cannot be extended, because it runs
    // another step. A run killed after its seed leaves the role, the person, the token and the collection; the whole step then passes
    // twice in a row, and its clean-up leaves nothing (issue #729). The run is killed while its browser is open, as the step's time
    // limit drops it, so the drop guard closes that browser and removes its profile (issue #865). CI runs this test.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis) and the test browser; the cloud runs it"]
    async fn a_run_killed_after_its_seed_does_not_fail_the_next_two_runs() {
        let (t, base) = crate::runner::local().await.unwrap();
        let editor = editor_id(&t).await.unwrap();
        // The killed run: seeded, the reader signed in, then dropped by a time limit with its browser open, before its clean-up.
        let (killed, profile) = (Made::default(), std::cell::RefCell::new(None));
        let run = async {
            seed(&t, &killed).await?;
            seed_token(&t, &editor, &killed).await?;
            let a = crate::driver::Admin::open_sized(&base, 1440, 900, false).await?;
            *profile.borrow_mut() = Some(a.profile().to_path_buf());
            a.sign_in(READER, crate::steps::auth::accounts::PASSWORD).await?;
            std::future::pending::<Result<(), String>>().await
        };
        let dropped = tokio::time::timeout(std::time::Duration::from_secs(120), run).await;
        assert!(dropped.is_err(), "the killed run ended on its own: {dropped:?}");
        let profile = profile.take().expect("the killed run opened its browser");
        // A child process of the browser may write once more while it dies: the guard tries again for 5 s.
        for _ in 0..60 {
            if !profile.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(!profile.exists(), "the dropped browser left its profile {}", profile.display());
        drop(killed);
        passes(&t, &base, "first").await;
        passes(&t, &base, "second").await;
        let tok = admin(&t).await.unwrap();
        let users = listed(&t, &tok, "/users", "email").await;
        assert!(users.contains(&"admin@example.com".to_string()) && !users.contains(&READER.to_string()), "{users:?}");
        assert!(!listed(&t, &tok, "/roles", "name").await.contains(&ROLE.to_string()));
        // A removed token stays listed as revoked.
        let tokens = t.call(Request::new("GET", "/tokens").token(Some(&tok))).await;
        let live = tokens.data().as_array().into_iter().flatten().filter(|k| k["name"] == TOKEN && k["status"] != "revoked").count();
        assert_eq!(live, 0, "{}", tokens.text);
        assert!(!listed(&t, &tok, "/collections", "collection").await.contains(&NOTES.to_string()));
    }
}
