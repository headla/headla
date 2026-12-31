//! The server status: the database, the cache and (for those who may see them) the background jobs, each with the same small mark
//! ("ok", or what needs a look) and, for the jobs, their counts in plain words.

use crate::app::state::AppState;
use crate::components::icons;
use crate::features::jobs::api as jobs_api;
use crate::features::settings::api as settings_api;
use crate::i18n::{dates, env, t};
use dioxus::prelude::*;
use headla_wire::jobs::Stats;

/// The jobs line of the card, with the badge colour: None for those who may not see jobs.
fn job_line(st: AppState) -> Option<(String, &'static str)> {
    let may = st.may_on("headla:jobs", "select");
    let stats = use_resource(move || async move {
        let _ = (st.version)();
        if may {
            jobs_api::stats(st).await
        } else {
            Err(String::new())
        }
    });
    let stats = stats.read().clone()?.ok()?;
    Some(summary(&stats))
}

/// "2 queued, 1 running, 3 failed (12.5% of the last day's jobs failed)" and the colour of its mark.
pub fn summary(stats: &Stats) -> (String, &'static str) {
    let mut line = t!(
        "settings-settings-queued-running-failed",
        queued = stats.queued,
        running = stats.running,
        failed = stats.failed
    );
    if let Some(rate) = stats.failure_percent {
        line.push(' ');
        line.push_str(&t!("settings-settings-of-last-day-s-jobs", rate = rate));
    }
    let color = if stats.failed > 0 { "orange" } else { "green" };
    (line, color)
}

/// A state mark: its word and an icon, as every status chip of the admin has (issue #341).
#[component]
fn Mark(color: String, word: String, testid: String) -> Element {
    rsx! {
        span { class: "badge {color}", "data-testid": "{testid}",
            if color == "green" { {icons::icon("check", 12)} } else { {icons::icon("x", 12)} }
            "{word}"
        }
    }
}

/// The time now, as the lists write a time ("Dec 2, 2026 at 16:35").
fn checked_now() -> String {
    let iso = headla_core::time::iso_of((crate::platform::time::now_ms() / 1000.0) as i64);
    dates::time(&iso, &env()).unwrap_or(iso)
}

#[component]
pub fn StatusCard() -> Element {
    let st = use_context::<AppState>();
    // "Check again" asks once more; the card says when it last asked (issue #341).
    let mut round = use_signal(|| 0u32);
    let health = use_resource(move || async move {
        let _ = ((st.version)(), round());
        (settings_api::health().await, checked_now())
    });
    let (result, checked) = match health.read().clone() {
        Some((r, at)) => (Some(r), at),
        None => (None, String::new()),
    };
    let checks = result.and_then(|h| h.ok()).map(|h| h.checks);
    let say = |part: Option<&String>| part.cloned().unwrap_or_else(|| "…".into());
    let pg = say(checks.as_ref().map(|c| &c.postgres));
    let redis = say(checks.as_ref().map(|c| &c.redis));
    let pg_color = if pg == "ok" { "green" } else { "red" };
    let redis_color = if redis == "ok" { "green" } else { "orange" };
    // The mark of the jobs is "ok", or says that something failed.
    let mark = |color: &str| {
        if color == "green" {
            t!("settings-status-ok")
        } else {
            t!("settings-status-attention")
        }
    };
    let word = |part: &str| {
        if part == "ok" {
            t!("settings-status-ok")
        } else {
            part.to_string()
        }
    };
    let jobs = job_line(st);
    rsx! {
        div { class: "settings-status", "data-testid": "system-status",
            // The page is called Server status: the card has no heading of its own (issue #341).
            dl { class: "kv", style: "margin:0",
                dt { {t!("settings-settings-database")} }
                dd { Mark { color: pg_color, word: word(&pg), testid: "status-postgres" } }
                dt { {t!("settings-settings-cache")} }
                dd { Mark { color: redis_color, word: word(&redis), testid: "status-redis" } }
                if let Some((line, color)) = jobs {
                    dt { {t!("settings-settings-background-jobs")} }
                    dd { span { class: "status-jobs", "data-testid": "status-jobs", "data-layout-ok": "wrap: the counts are a sentence and take two lines on a phone",
                        Mark { color, word: mark(color), testid: "status-jobs-mark" }
                        span { class: "dimmed", "{line}" }
                    } }
                }
            }
            div { class: "status-foot",
                if !checked.is_empty() {
                    span { class: "dimmed small", "data-testid": "status-checked", {t!("settings-status-checked-at", time = crate::i18n::isolate(&checked))} }
                }
                button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "status-check-again",
                    onclick: move |_| round += 1, {t!("settings-status-check-again")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jobs_line_counts_and_turns_orange_when_something_failed() {
        let busy = Stats {
            queued: 2,
            running: 1,
            failed: 3,
            failure_percent: Some(12.5),
            ..Stats::default()
        };
        let (line, color) = summary(&busy);
        assert_eq!(
            line,
            "2 queued, 1 running, 3 failed (12.5% of the last day's jobs failed)"
        );
        assert_eq!(color, "orange");
        let (line, color) = summary(&Stats::default());
        assert_eq!(
            (line.as_str(), color),
            ("0 queued, 0 running, 0 failed", "green")
        );
    }
}
