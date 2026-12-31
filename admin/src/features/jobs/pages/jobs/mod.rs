//! Jobs: the background queue as a table (queued, running, done, failed,
//! cancelled) with a state and name filter, the details of a job in the
//! right panel (payload, error, runs) and Retry or Cancel. Superusers only by default.

mod rows;
mod table;

use crate::components::PageHead;
use crate::i18n::t;
use dioxus::prelude::*;
use table::JobTable;

/// How often the page looks at the queue again, in milliseconds.
const REFRESH_MS: u32 = 15_000;

/// The state tabs: (key, label), where `all` has no state filter. Every tab is a word alone: the queue keeps no count of all the jobs done,
/// so no tab has a count and none looks different (issue #341); the footer says how many the open tab lists, the server status how many wait.
pub fn tabs() -> Vec<(String, String)> {
    vec![
        ("all".into(), t!("jobs-jobs-all")),
        ("queued".into(), t!("jobs-jobs-queued-tab")),
        ("running".into(), t!("jobs-jobs-running-tab")),
        ("done".into(), t!("common-done")),
        ("failed".into(), t!("jobs-jobs-failed-tab")),
        ("cancelled".into(), t!("common-cancelled")),
    ]
}

#[component]
pub fn JobsPage() -> Element {
    let mut tick = use_signal(|| 0u32);
    // Look again now and then: jobs move on their own.
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(REFRESH_MS).await;
            tick += 1;
        }
    });
    rsx! {
        PageHead { icon: "zap",
            title: t!("common-jobs"),
            subtitle: t!("jobs-jobs-work-that-runs-in-background"),
        }
        JobTable { tick }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_is_a_word_without_a_count() {
        let t = tabs();
        let labels: Vec<&str> = t.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(
            labels,
            ["All", "Queued", "Running", "Done", "Failed", "Cancelled"]
        );
        assert_eq!(t[0].0, "all");
    }
}
