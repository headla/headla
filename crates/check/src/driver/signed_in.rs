//! For the tests of the driver that need a real page: a server in this process and a browser in which the demo's administrator is signed in.

use super::Admin;
use crate::target::Target;

/// The server, which has to outlive the browser, and the browser.
pub(super) async fn signed_in() -> (Target, Admin) {
    let (target, base) = crate::runner::local().await.unwrap();
    let a = Admin::open(&base).await.unwrap();
    a.sign_in("admin@example.com", crate::password::demo())
        .await
        .unwrap();
    (target, a)
}
