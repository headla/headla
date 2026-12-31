//! Tests of the clean-up helper of the self-test steps (issue #729).

use super::*;
use serde_json::json;
use std::cell::RefCell;

// Moved here from `role_settings.rs` with the helper it tests (review of #546), and extended: a 200 or a 403 is not a removal.
#[tokio::test]
async fn the_clean_up_tries_every_path_and_reports_each_failure() {
    let tried = RefCell::new(Vec::new());
    let removed = remove_each(
        vec![
            "/tokens/1".into(),
            "/users/2".into(),
            "/roles/3".into(),
            "/fields/a/b".into(),
        ],
        |path: String| {
            tried.borrow_mut().push(path.clone());
            async move {
                match path.as_str() {
                    "/tokens/1" => (500, "down".to_string()),
                    "/users/2" => (404, String::new()),
                    "/roles/3" => (403, "no".to_string()),
                    _ => (200, "kept".to_string()),
                }
            }
        },
    )
    .await;
    assert_eq!(
        *tried.borrow(),
        ["/tokens/1", "/users/2", "/roles/3", "/fields/a/b"]
    );
    assert_eq!(
        removed,
        Err("the clean-up could not remove /tokens/1: 500 down; /roles/3: 403 no; /fields/a/b: 200 kept".to_string())
    );
    let fine = remove_each(vec!["/roles/3".into()], |_| async { (204, String::new()) });
    assert_eq!(fine.await, Ok(()));
}

// The closest test is the one above; it cannot be extended, because it never waits: a removal that hangs must end at the limit.
#[tokio::test]
async fn a_clean_up_that_hangs_ends_at_its_limit_and_says_so() {
    let hung = within(
        Duration::from_millis(50),
        remove_each(vec!["/roles/3".into()], |_| {
            std::future::pending::<(u16, String)>()
        }),
    );
    assert_eq!(
        hung.await,
        Err("the clean-up did not finish in 1 s".to_string())
    );
    assert_eq!(CLEAN_LIMIT, Duration::from_secs(30));
    // A list call that hangs is held to the same limit as the removals (issue #865): the look-up and the removals run as one.
    let names = Names {
        roles: &["Reader"],
        ..Names::NONE
    };
    let listing = find_and_remove(
        names,
        |_| std::future::pending::<(u16, Value)>(),
        |_| async { (204, String::new()) },
    );
    assert_eq!(
        within(Duration::from_millis(50), listing).await,
        Err("the clean-up did not finish in 1 s".to_string())
    );
}

// The closest test is the first one; it cannot be extended, because it knows no list answers: the leftovers are found by name in them.
#[test]
fn leftovers_are_found_by_their_fixed_names_tokens_and_people_before_roles_and_roles_before_policies(
) {
    let users = json!([{"id": "u1", "email": "reader@example.com"}, {"id": "u2", "email": "admin@example.com"}]);
    let roles = json!([{"id": "r1", "name": "Reader"}, {"id": "r2", "name": "Editor"}, {"id": "r3", "name": "Reader"}]);
    let tokens = json!([{"id": "k1", "name": "Check"}, {"id": "k2", "name": "Other"}, {"id": "k3", "name": "Check", "status": "revoked"}]);
    let fields = json!([{"collection": "articles", "field": "note"}, {"collection": "authors", "field": "note"}]);
    let collections = json!([{"collection": "reader_notes"}, {"collection": "articles"}]);
    // Files have numbered keys (issue #865).
    let files = json!([{"id": 7, "filename": "selftest-picture.png"}, {"id": 8, "filename": "holiday.png"}]);
    let policies = json!([{"id": "p1", "name": "Reads"}, {"id": "p2", "name": "Writes"}]);
    let names = Names {
        users: &["reader@example.com"],
        roles: &["Reader"],
        tokens: &["Check"],
        fields: &[
            ("articles", "note"),
            ("articles", "gone"),
            ("reader_notes", "title"),
        ],
        collections: &["reader_notes", "gone_too"],
        files: &["selftest-picture.png"],
        policies: &["Reads"],
    };
    let lists = [users, roles, tokens, fields, collections, files, policies];
    assert_eq!(
        leftover_paths(names, &lists),
        ["/tokens/k1", "/users/u1", "/roles/r1", "/roles/r3", "/access-policies/p1", "/fields/articles/note", "/collections/reader_notes", "/files/7"],
        "a field or collection that is not there is left alone (its DELETE answers 403), and a field goes with its own collection"
    );
    // Nothing left from an earlier run: nothing to remove.
    let empty: Lists = std::array::from_fn(|_| json!([]));
    assert!(leftover_paths(names, &empty).is_empty());
}

// The closest test is the one above; it cannot be extended, because it calls `leftover_paths` with handmade lists and no API. This
// one drives the look-up and the removals together with a fake API (issue #865): only the lists the names need are read, what is
// found is removed, and a list the API refuses fails the clean-up before anything is removed.
#[tokio::test]
async fn leftovers_reads_only_the_lists_it_needs_removes_what_it_finds_and_fails_on_a_refused_list()
{
    let names = Names {
        roles: &["Reader"],
        files: &["selftest-picture.png"],
        ..Names::NONE
    };
    let (read, removed) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let api = |refuse: Option<&'static str>| {
        let (read, removed) = (&read, &removed);
        let get = move |path: &'static str| {
            read.borrow_mut().push(path);
            let rows = match path {
                "/roles" => json!([{"id": "r1", "name": "Reader"}, {"id": "r2", "name": "Editor"}]),
                _ => json!([{"id": 7, "filename": "selftest-picture.png"}]),
            };
            async move {
                if refuse == Some(path) {
                    (500, Value::Null)
                } else {
                    (200, rows)
                }
            }
        };
        let delete = move |path: String| {
            removed.borrow_mut().push(path);
            async { (204, String::new()) }
        };
        (get, delete)
    };
    let (get, delete) = api(None);
    assert_eq!(find_and_remove(names, get, delete).await, Ok(()));
    assert_eq!(*read.borrow(), ["/roles", "/files?limit=-1"]);
    assert_eq!(*removed.borrow(), ["/roles/r1", "/files/7"]);
    removed.borrow_mut().clear();
    let (get, delete) = api(Some("/files?limit=-1"));
    assert_eq!(
        find_and_remove(names, get, delete).await,
        Err("the leftovers could not be listed: GET /files?limit=-1 answered 500".to_string())
    );
    assert!(
        removed.borrow().is_empty(),
        "nothing is removed from a half-read list: {:?}",
        removed.borrow()
    );
}

// The closest test is the first one; it cannot be extended, because it checks the removals of one list, not the results of several
// clean-ups. A step's checks and each of its clean-ups fail apart, and every failure is reported together (issue #865).
#[test]
fn a_step_reports_its_own_failure_and_every_failed_clean_up_together() {
    let fine: Result<u8, String> = Ok(3);
    assert_eq!(all(fine.clone(), [Ok(()), Ok(())]), Ok(3));
    assert_eq!(
        all(fine, [Ok(()), Err("off: 500".into())]),
        Err("off: 500".to_string())
    );
    let failed: Result<u8, String> = Err("the menu is wrong".into());
    assert_eq!(
        all(
            failed,
            [Err("off: 500".into()), Ok(()), Err("removal: 403".into())]
        ),
        Err("the menu is wrong; off: 500; removal: 403".to_string())
    );
}
