//! A request that names an object the caller may not reach gets the answer of one that names an object that does not exist, and changes
//! nothing (issue #1376; OWASP ASVS 5.0.0 V8.2.2 and V8.2.3), through the real app and PostgreSQL. The routes come from the router, what is
//! sent from `object_ids.table`.
//!
//! Closest existing tests: `file_targets_hold` (`common/tampering.rs`, used by `files.rs`) and
//! `an_item_hidden_by_a_row_policy_looks_like_a_missing_one` (`api_tokens.rs`). They cannot be extended: the first reads three routes by a
//! number, the second names two methods by hand, so a new route is never in them.

mod common;
#[allow(dead_code)]
mod matrix;
mod tamper;

use headla_api::http::routes::routes;
use headla_services::files::storage::{Memory, Storage};
use headla_testkit::router_list::routes_of;
use headla_testkit::with_env;
use tamper::all_faults;
use tamper::judge::{
    not_reached, not_refused_alike, quotes_the_database, seen, told_apart, unexpected, without_ids,
    without_what_is_new, Fault,
};
use tamper::table::{names, parse, unnamed, Line, Reach};
use tamper::things::Sender;
use tamper::world::fingerprint;

fn lines() -> Vec<Line> {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(dir.join("tests/object_ids.table")).unwrap();
    parse(&text).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

async fn check(sender: Sender) {
    with_env(true, |env| async move {
        let found = all_faults(&env, &lines(), sender).await;
        assert!(found.is_empty(), "{}:\n{}", found.len(), found.join("\n"));
    })
    .await;
}

#[tokio::test]
async fn another_persons_object_looks_like_a_missing_one_to_a_person_on_every_route() {
    check(Sender::Person).await;
}

#[tokio::test]
async fn another_persons_object_looks_like_a_missing_one_to_an_api_token_on_every_route() {
    check(Sender::Token).await;
}

#[test]
fn every_route_that_takes_an_id_is_in_the_table() {
    let (lines, routes) = (lines(), routes_of(&routes()));
    assert_eq!(unnamed(&lines, &routes), Vec::<String>::new());
    // A planted route, one of whose IDs is never tried, and a line whose route is gone.
    let planted = ["GET /a/{id}/b/{key}", "POST /auth/{method}/start", "GET /c"].map(String::from);
    let line = parse("GET /a/{id}/b/{key} | own | /a/<note>/b/1\nGET /d/{id} | own | /d/<note>");
    assert_eq!(
        unnamed(&line.unwrap(), &planted),
        [
            "GET /a/{id}/b/{key}: no line of the table tries {key}",
            "GET /d/{id}: the router has no such route"
        ]
    );
    assert_eq!(unnamed(&[], &planted).len(), 2);
}

#[test]
fn a_line_says_who_reaches_the_object_and_names_one() {
    let read =
        parse("# a comment\n\nPATCH /a/{id} | area! #12: told apart, changed notes | /a/<x> | {\"k\": \"<y> | <x>\"}").unwrap();
    assert_eq!((read[0].reach, read[0].issue), (Reach::Area, Some(12)));
    assert_eq!(read[0].expected, ["told apart", "changed notes"]);
    assert!(!read[0].saves());
    let saves = parse("PATCH /a/{id} | own, saves drafts, log | /a/<x>").unwrap();
    assert!(saves[0].saves());
    assert_eq!((saves[0].reach, saves[0].issue), (Reach::Own, None));
    assert_eq!(saves[0].expected, ["changed drafts", "changed log"]);
    assert_eq!(read[0].body, "{\"k\": \"<y> | <x>\"}");
    assert_eq!(names("/a/<x>/<y> <x>"), ["x", "y"]);
    for bad in [
        "GET /a/{id}",
        "GET /a/{id} | all | /a/<x>",
        // A known fault names its issue and what is wrong.
        "GET /a/{id} | own! | /a/<x>",
        "GET /a/{id} | own! told apart | /a/<x>",
        "GET /a/{id} | own! #12 | /a/<x>",
        "GET /a/{id} | own! #12: | /a/<x>",
        "GET /a/{id} | own! #12: changed | /a/<x>",
        "GET /a/{id} | own! #12: told apart, broken | /a/<x>",
        "GET /a/{id} | own, saves  | /a/<x>",
        "GET /a/{id} | own | a/<x>",
        "GET /a/{id} | own | /a/1",
    ] {
        assert!(parse(bad).unwrap_err()[0].starts_with(bad), "{bad}");
    }
}

/// A test of the test: "nothing changed" sees a job of this project's queue that is new or changed, and none of another project's, and the
/// bytes of a file that are gone or others while its row stays. The closest test is the one of an API token above; it cannot be extended,
/// because it passes as long as every request is refused.
#[tokio::test]
async fn a_job_or_a_stored_file_that_a_refused_request_changes_is_seen() {
    with_env(false, |env| async move {
        let queue = |schema: &str| headla_core::queue_name(Some(schema));
        let (ours, theirs) = (queue(&env.schema), queue(&format!("{}_other", env.schema)));
        let add = "INSERT INTO apalis.jobs (id, job_type, job, status, attempts, max_attempts) VALUES ($1 || '-job', $1, ''::bytea, 'Pending', 0, 3)";
        let change = "UPDATE apalis.jobs SET status = 'Killed' WHERE job_type = $1";
        let store = Memory::default();
        store.put("theirs", vec![1]).await.unwrap();
        let mut changed = vec![];
        for (sql, queue) in [(add, &theirs), (add, &ours), (change, &ours)] {
            let before = fingerprint(&env, &store).await;
            sqlx::query(sql).bind(queue).execute(&env.db.pool).await.unwrap();
            changed.push(differ(&before, &fingerprint(&env, &store).await));
        }
        let whole = fingerprint(&env, &store).await;
        store.put("theirs", vec![2]).await.unwrap();
        let other = fingerprint(&env, &store).await;
        store.forget("theirs").await.unwrap();
        let gone = fingerprint(&env, &store).await;
        for (before, after) in [(&whole, &other), (&other, &gone)] {
            assert_eq!(differ(before, after), ["stored files"]);
        }
        let clear = "DELETE FROM apalis.jobs WHERE job_type = $1";
        sqlx::query(clear).bind(&theirs).execute(&env.db.pool).await.unwrap();
        assert_eq!(changed, [vec![], vec!["apalis.jobs"], vec!["apalis.jobs"]]);
    })
    .await;
}

/// The tables whose fingerprint is not the same.
fn differ(before: &[(String, String)], after: &[(String, String)]) -> Vec<String> {
    let differ = before.iter().zip(after).filter(|(b, a)| b != a);
    differ.map(|((table, _), _)| table.clone()).collect()
}

/// A known fault excuses itself and no other, and only while it is there. The closest test is
/// `a_line_says_who_reaches_the_object_and_names_one`; it cannot be extended, because it reads lines and judges no answer.
#[test]
fn a_known_fault_hides_no_other_fault_of_its_line() {
    let found = ["notes", "users"].map(Fault::changed);
    let expected = |kinds: &[&str]| kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    assert!(unexpected(&found, &expected(&["changed notes", "changed users"])).is_empty());
    let one = unexpected(&found, &expected(&["changed notes"]));
    assert_eq!(one, ["a tampered request changed users"]);
    let gone = unexpected(&found[..1], &expected(&["changed notes", "told apart"]));
    assert_eq!(gone, ["no longer told apart, so take that out of the line"]);
    assert_eq!(unexpected(&found, &[]).len(), 2);
}

/// Every known fault of the table is named in the checklist, where the requirement stays "partly met" until its issue is done. The closest
/// test is the one of the lines above; it cannot be extended, because it reads lines of its own and not those of the table.
#[test]
fn the_checklist_names_the_issue_of_every_known_fault() {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
    let checklist = std::fs::read_to_string(dir.join("../../docs/asvs.md")).unwrap();
    let row = checklist.lines().find(|l| l.starts_with("| V8.2.2 |"));
    let (_, issues) = row.unwrap().split_once("; issue: ").unwrap();
    let issues = issues.split(';').next().unwrap();
    let named: Vec<&str> = issues.split(", ").collect();
    for issue in lines().iter().filter_map(|l| l.issue) {
        assert!(named.contains(&format!("#{issue}").as_str()), "#{issue}");
    }
}

/// A test of the test: the answers of a route that leaks, that is broken, or that lets a caller in are faults.
#[test]
fn a_leaking_route_a_broken_route_and_an_open_route_are_faults() {
    let answer = |status: u16, body: &str, id: &str| {
        let headers = [("x-request-id", id), ("location", id)];
        let headers = headers.map(|(n, v)| (n.to_string(), v.to_string()));
        seen(
            (status, &headers, body.as_bytes()),
            &[("note".into(), id.into())],
        )
    };
    let hidden = answer(404, "no item 7 at /items/7", "7");
    let missing = answer(404, "no item 99 at /items/99", "99");
    assert_eq!(told_apart(&hidden, &missing), None);
    assert_eq!(not_refused_alike(&hidden, &missing), None);
    for leak in [
        answer(403, "no item 7 at /items/7", "7"),
        answer(404, "not your item 7 at /items/7", "7"),
        answer(404, "no item 77 at /items/7", "7"),
    ] {
        for fault in [
            told_apart(&leak, &missing),
            not_refused_alike(&leak, &missing),
        ] {
            assert_eq!(fault.unwrap().kind, "told apart", "{leak:?}");
        }
    }
    assert_eq!(quotes_the_database(&missing), None);
    let quoted = answer(400, "violates foreign key Constraint \"notes_about\"", "7");
    let fault = quotes_the_database(&quoted).unwrap();
    assert_eq!(fault.kind, "quotes the database");
    let open = answer(200, "[]", "7");
    assert_eq!(told_apart(&open, &open), None);
    assert_eq!(not_refused_alike(&open, &open).unwrap().kind, "let in");

    // What a request saved has a new ID and new times in each answer; everything else is compared.
    let saved = |id: u8, about: &str| {
        let data =
            serde_json::json!({"id": id, "created_at": id, "updated_at": id, "about": about});
        without_what_is_new(serde_json::json!({ "data": data }).to_string().as_bytes())
    };
    assert_eq!(saved(1, "x"), saved(2, "x"));
    assert_ne!(saved(1, "x"), saved(1, "y"));
    assert_eq!(without_what_is_new(b"no JSON"), b"no JSON");

    let own = |method: &str, status: u16, body: &str| {
        not_reached(method, (status, body.as_bytes()), &["Mine".to_string()])
    };
    assert_eq!(own("GET", 200, "{\"title\": \"Mine\"}"), None);
    assert_eq!(own("DELETE", 204, ""), None);
    assert!(own("GET", 200, "{\"title\": \"Theirs\"}").is_some());
    assert!(own("DELETE", 404, "{}").is_some());

    let ids = [("a".to_string(), "1".to_string())];
    assert_eq!(
        without_ids("1 11 a1 /1/ \"1\" é1", &ids),
        "<a> 11 a1 /<a>/ \"<a>\" é1"
    );
}
