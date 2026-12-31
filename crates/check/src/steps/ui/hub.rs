//! Getting to a management page the way a person does (issues #313 and #343): Users and Activity are entries of the sidebar; the setup pages are
//! in the list of the hub (a select on a phone), behind the one Settings entry. A step that wants a page clicks its entry, after the Settings entry when it is not there.

use crate::driver::Admin;

/// Open the management page whose entry has the test id `entry` (`nav-users`, `nav-jobs`, ...).
pub(crate) async fn go(a: &Admin, entry: &str) -> Result<(), String> {
    let selector = format!("[data-testid={entry}]");
    // A page that is still loading has no sidebar yet: without this wait the entry looks missing and the
    // click on the Settings entry gave up after 45 s on a cold build machine (issue #375). Wait for the entry or the
    // Settings entry that leads to it, and for the page to be still, before counting and clicking.
    a.wait_loaded(&format!("{selector}, [data-testid=nav-hub]")).await?;
    if a.count(&selector).await == 0 {
        a.click("[data-testid=nav-hub]").await?;
        a.wait("[data-testid=hub-nav]").await?;
    }
    // On a phone the list of the hub is a select (issue #342): a person picks the page there.
    let picked: bool = a.eval(&format!("(() => {{ const l = document.querySelector('.hub-nav {selector}'); return !!l && !l.offsetParent; }})()")).await?;
    if picked {
        return a.choose("[data-testid=hub-pick]", entry).await;
    }
    a.click(&selector).await
}
