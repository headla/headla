//! A browser used for one job and then closed (issue #530): the close comes whatever the job returned, so a failed job never
//! leaves a headless browser behind.

use super::Admin;

impl Admin {
    /// Run `job` with this browser, close it, and return what the job returned.
    pub async fn then_close<T>(
        self,
        job: impl AsyncFnOnce(&Admin) -> Result<T, String>,
    ) -> Result<T, String> {
        let result = job(&self).await;
        self.close().await;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::Admin;
    use std::time::Duration;

    /// Whether a running process was started with `profile` on its command line (Linux: read from `/proc`).
    fn running_with(profile: &str) -> bool {
        let Ok(dir) = std::fs::read_dir("/proc") else {
            return false;
        };
        dir.flatten().any(|p| {
            std::fs::read(p.path().join("cmdline"))
                .map(|c| String::from_utf8_lossy(&c).contains(profile))
                .unwrap_or(false)
        })
    }

    // The closest tests are the window tests of `phone.rs`; they cannot be extended, because they check the pure merge of two
    // results and start no browser. This one starts the test browser on the in-process server, the job fails, and the error
    // comes back with no browser left running.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis) and the test browser; the cloud runs it"]
    async fn a_failed_job_returns_its_error_and_leaves_no_browser_running() {
        let (_t, base) = crate::runner::local().await.unwrap();
        let a = Admin::open(&base).await.unwrap();
        let profile = a.browser.folder().to_string_lossy().to_string();
        assert!(running_with(&profile), "the browser runs during the job");
        let result: Result<(), String> = a.then_close(async |_| Err("the job failed".into())).await;
        assert_eq!(result, Err("the job failed".into()));
        for _ in 0..50 {
            if !running_with(&profile) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("a browser with the profile {profile} still runs after the job failed");
    }
}
