//! The browser as it was right after the sign-in (issue #1062). The steps of the main browser share it, and a step may leave another window
//! size, an open form with unsaved changes, a closed details panel or other choices the browser remembers. In a run of every step the
//! next ones happened to put that right; in a shard they may not be there. So every step starts from the same browser.

use super::Admin;

/// The start page of a person who is signed in, or the sign-in form when a step left the browser signed out.
const START: &str = "[data-testid=app-header], [data-testid=login-email]";

impl Admin {
    /// Put the window, the colour scheme and what the browser remembers back as they were when it opened, and open the start page. The
    /// session stays: it is a cookie. What goes wrong here is told by the step that comes next.
    pub async fn start_again(&self) {
        let _ = self.clear_size().await;
        let _ = self.set_media(false, false).await;
        let _ = self
            .eval::<bool>("(localStorage.clear(), sessionStorage.clear(), true)")
            .await;
        let _ = self.goto("/admin/").await;
        let _ = self.wait_loaded(START).await;
    }
}

#[cfg(test)]
mod tests {

    /// The closest test is `a_failed_job_returns_its_error_and_leaves_no_browser_running` in `closing.rs`; it ends its browser, and this
    /// one goes on with it: what a step left behind is gone, and the person is still signed in.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis) and the test browser; the cloud runs it"]
    async fn a_step_starts_in_the_browser_as_it_was_after_the_sign_in() {
        let (_target, a) = crate::driver::signed_in::signed_in().await;
        let state = "[innerWidth, matchMedia('(prefers-color-scheme: dark)').matches, localStorage.getItem('left'), \
            location.pathname, !!document.querySelector('[data-testid=app-header]')].join('|')";
        a.start_again().await;
        let before: String = a.eval(state).await.unwrap();
        a.resize(390, 844).await.unwrap();
        a.set_media(true, true).await.unwrap();
        a.goto("/admin/content/articles/new").await.unwrap();
        a.type_into("[data-testid=field-title]", "Not saved")
            .await
            .unwrap();
        a.eval::<bool>("(localStorage.setItem('left', 'x'), true)")
            .await
            .unwrap();
        a.start_again().await;
        let after: String = a.eval(state).await.unwrap();
        a.close().await;
        assert_eq!(after, before);
        assert!(
            after.starts_with("1280|false||/admin") && after.ends_with("|true"),
            "{after}"
        );
    }
}
