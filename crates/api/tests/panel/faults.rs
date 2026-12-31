//! A database error at any read of a browser's sign-in or renewal (issue #1251): it never signs out a person who may use the admin, and
//! it never leaves a session whose tokens nobody has.
//!
//! The closest tests are `a_browser_refresh_after_the_switch_went_off_is_403_and_the_session_ends` and
//! `a_browser_sign_in_without_panel_access_is_403_and_leaves_no_session_and_no_cookie` in `panel.rs`. They need reads that work, and
//! that file is near the 300-line limit.

use super::{common, Rig, CLEARED, EDITOR};
use headla_api::{AppState, Edge};
use headla_testkit::failing_snapshot::FailingReads;
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn rig(env: &Env) -> (Rig, Arc<FailingReads>) {
    let (services, reads) = env.services_with_failing_reads();
    let services = Arc::new(services);
    let edge = Edge::standard(&services);
    let app = headla_api::router(AppState { services, edge }, axum::Router::new());
    let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
    (Rig { app, admin }, reads)
}

#[tokio::test]
async fn a_read_that_fails_during_a_renewal_keeps_the_cookie_and_the_session() {
    with_env(true, |env| async move {
        let (rig, reads) = rig(&env).await;
        // The reads of a renewal, all before the token is replaced: may the person's roles be used from this address, may they use the
        // admin, the address once more by the renewal itself, and the roles in the new access token.
        for read in 0..4 {
            let open = rig.editor_opens("/auth/login", &[]).await;
            let cookie = open.cookie("headla_refresh").expect("a session");
            fails_at(&rig, &reads, read, &cookie).await;
            // The same cookie still renews, and so does the one it gives: the browser never holds a dead cookie.
            let again = rig.renew(&cookie).await;
            assert_eq!(again.status, 200, "read {read}: {}", again.body);
            let next = again.cookie("headla_refresh").expect("a new cookie");
            let later = rig.renew(&next).await;
            assert_eq!(later.status, 200, "read {read}: {}", later.body);
            assert!(later.cookie("headla_refresh").is_some(), "read {read}");
        }
        an_api_client_keeps_its_token(&rig, &reads).await;
        // A cookie that is nobody's is still removed.
        let unknown = rig.renew("made up").await;
        assert_eq!(unknown.status, 401);
        assert_eq!(unknown.all("set-cookie"), [CLEARED]);
    })
    .await;
}

/// An API client sends its token in the body (issue #1398). Its renewal reads the roles twice, for the address and for the access
/// token; after a fault of either the same token renews, and so does the one it gives.
async fn an_api_client_keeps_its_token(rig: &Rig, reads: &FailingReads) {
    let post = |path: &'static str, body: Value| async move {
        let (status, answer) = common::send(&rig.app, "POST", path, None, &body.to_string()).await;
        (status, answer["data"]["refresh_token"].clone())
    };
    let login = json!({"email": EDITOR, "password": EDITOR_PW});
    for read in 0..2 {
        let (_, token) = post("/auth/login", login.clone()).await;
        reads.fail(read, 1);
        let (failed, _) = post("/auth/refresh", json!({"refresh_token": token})).await;
        assert_eq!((failed, reads.left()), (500, 0), "read {read}");
        let (again, next) = post("/auth/refresh", json!({"refresh_token": token})).await;
        assert_eq!(again, 200, "read {read}");
        let (later, _) = post("/auth/refresh", json!({"refresh_token": next})).await;
        assert_eq!(later, 200, "read {read}");
    }
}

/// The renewal with `cookie` whose read number `read` fails answers 500 and leaves the cookie alone.
async fn fails_at(rig: &Rig, reads: &FailingReads, read: usize, cookie: &str) {
    reads.fail(read, 1);
    let failed = rig.renew(cookie).await;
    assert_eq!((failed.status, reads.left()), (500, 0), "read {read}");
    assert!(failed.all("set-cookie").is_empty(), "read {read}");
}

/// A browser that left the page before the answer with its new cookie came sends the replaced one. The closest test is the one above;
/// it is at the function length limit, and there no renewal comes before the fault.
#[tokio::test]
async fn a_read_that_fails_during_a_raced_renewal_keeps_the_grace() {
    with_env(true, |env| async move {
        let (rig, reads) = rig(&env).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        let replaced = open.cookie("headla_refresh").expect("a session");
        let renewed = rig.renew(&replaced).await;
        let next = renewed.cookie("headla_refresh").expect("a new cookie");
        // The four reads of a renewal, and the roles once more for the token of the grace.
        for read in 0..5 {
            fails_at(&rig, &reads, read, &replaced).await;
        }
        let raced = rig.renew(&replaced).await;
        assert_eq!(raced.status, 200, "{}", raced.body);
        assert!(raced.all("set-cookie").is_empty(), "it keeps the new one");
        assert_eq!(rig.renew(&next).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn a_read_that_fails_during_a_browser_sign_in_leaves_no_session() {
    with_env(true, |env| async move {
        let (rig, reads) = rig(&env).await;
        let mut failed = 0;
        loop {
            reads.fail(failed, 1);
            let open = rig.editor_opens("/auth/login", &[]).await;
            let came = reads.left() == 0;
            reads.fail(0, 0);
            if !came {
                assert_eq!(open.status, 200, "{}", open.body);
                break;
            }
            assert_eq!(open.status, 500, "read {failed}: {}", open.body);
            assert_eq!(open.cookie("headla_refresh"), None, "read {failed}");
            assert_eq!(rig.sessions(EDITOR).await, 0, "read {failed}");
            failed += 1;
            assert!(failed < 20, "a sign-in has fewer reads");
        }
        // The two reads after the session is made are the person of its token and whether they may use the admin.
        assert!(failed >= 4, "{failed} reads");
        assert_eq!(rig.sessions(EDITOR).await, 1);
    })
    .await;
}
