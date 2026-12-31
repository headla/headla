//! The work a request hands to a task of its own still takes the connections of its caller (issue #1861): an export. The closest
//! test is `an_export_that_is_given_up_holds_its_turn_until_its_read_ends` in `export.rs`; it cannot be extended, because it counts turns and
//! not connections. Over HTTP: `crates/api/tests/visitors.rs`.

use headla_core::files::Limits;
use headla_core::{Caller, Query};
use headla_services::files::storage::Memory;
use headla_services::files::Upload;
use headla_services::{caller_is, in_request_of, Whose};
use headla_testkit::{with_env, ADMIN_PW};
use std::sync::Arc;

#[tokio::test]
async fn an_export_of_a_visitor_takes_a_visitors_connection_and_one_of_a_person_does_not() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let q = Query::default();
        for (caller, theirs) in [(&admin, false), (&Caller::anon(), true)] {
            // In no request, so only the task itself can say whose work it is.
            let made = env.services.items.export("authors", &q, caller, "csv");
            made.await.unwrap();
            assert_eq!(env.db.pool.visitors.size() > 0, theirs);
        }
    })
    .await;
}

/// An upload is kept in a task, and its bytes in another one; both are the work of whoever the request says (issue #1978). A visitor cannot
/// upload (issue #742), so a request that signs in stands for "not the others" here. The closest test is the one above; it cannot be
/// extended, because an export says itself whose work it is, in no request, and an upload takes that from its request. The place of the files
/// is a new one that no project has claimed: the second task asks the database only then, for the id of the project.
#[tokio::test]
async fn an_upload_takes_the_connections_of_the_request_that_sends_it() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let up = Upload {
            filename: "note.txt".into(),
            bytes: b"kept by a task".to_vec(),
            ..Upload::default()
        };
        let services = env.offline_services();
        let unclaimed = services.with_files(Arc::new(Memory::default()), Limits::default());
        let others = env.take_connections_of_others().await;
        let kept = in_request_of(Whose::SignIn, unclaimed.files.upload(up, &admin)).await;
        drop(others);
        assert_eq!(kept.unwrap()["filename"], "note.txt");
    })
    .await;
}

#[tokio::test]
async fn a_request_is_the_work_of_its_caller_until_the_caller_is_known() {
    with_env(false, |env| async move {
        let read = || async { env.repos.settings.get().await.map(|_| ()) };
        in_request_of(Whose::Person, read()).await.unwrap();
        let known = async {
            caller_is(false);
            read().await
        };
        in_request_of(Whose::Visitor, known).await.unwrap();
        assert_eq!(env.db.pool.visitors.size(), 0);
        in_request_of(Whose::Visitor, read()).await.unwrap();
        assert!(env.db.pool.visitors.size() > 0);
    })
    .await;
}
