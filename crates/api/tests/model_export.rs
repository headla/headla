//! Issue #1408: `GET /model/export` answers an error when the roles, access policies or grants can not be read, never a 200 without them.
//!
//! The closest test is `an_exported_grant_belongs_to_an_exported_role_or_policy` (`crates/server/tests/access_policy_grants.rs`). It
//! cannot be extended: the merge gate's mutation run (#521) runs only the tests of the crate it changes, and this one needs a database
//! that stops answering in the middle of a request.

mod common;

use headla_testkit::{with_env, MembershipReads};

/// More reads of the memberships than one export makes: one for each look at the permissions and one for each role.
const MANY: u32 = 60;

#[tokio::test]
async fn an_export_whose_access_can_not_be_read_is_an_error() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let policy = r#"{"name": "Reviewing"}"#;
        let made = common::send(&app, "POST", "/access-policies", Some(&admin), policy).await;
        assert!(made.0 < 300, "{}", made.1);
        let database = MembershipReads::counted(&env.db.pool).await;
        let export = || common::send(&app, "GET", "/model/export", Some(&admin), "");
        let (status, whole) = export().await;
        assert_eq!(status, 200, "{whole}");
        for list in ["roles", "access_policies", "grants"] {
            let filled = whole["data"][list]
                .as_array()
                .is_some_and(|l| !l.is_empty());
            assert!(filled, "{list}: {whole}");
        }
        for reads in 0..MANY {
            database.allow(reads).await;
            let (status, answer) = export().await;
            if status == 200 {
                assert!(answer == whole, "a part is missing after {reads} reads");
                // The sign-in's look at the permissions, that of the export and the members of a role at least.
                assert!(reads >= 3, "only {reads} exports failed");
                return;
            }
            assert!(status >= 500, "{status} after {reads} reads: {answer}");
        }
        panic!("no export succeeded within {MANY} reads");
    })
    .await;
}
