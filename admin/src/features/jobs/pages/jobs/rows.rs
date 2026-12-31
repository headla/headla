//! The jobs table's columns and rows: what the job is, its state and runs, when
//! it last finished, why it failed, and the action that fits its state.

use crate::components::data_table::{Column, Row};
use crate::components::{badge_width, date_width, label_of, MomentText, StatusBadge};
use crate::i18n::{dates, dates::Style, env, isolate, t};
use dioxus::prelude::*;
use headla_wire::jobs::Job;

pub fn columns() -> Vec<Column> {
    vec![
        // The list fits the card beside the Settings hub list without a sideways scroll (issue #1061).
        Column::new("name", &t!("jobs-jobs-job")).min(150).grow(),
        Column::new("state", &t!("common-status")).min(badge_width(&[
            "queued",
            "running",
            "done",
            "failed",
            "cancelled",
        ])),
        Column::new("attempts", &t!("jobs-jobs-runs")).min(76),
        Column::new("when", &t!("jobs-jobs-finished-or-due")).min(date_width(Style::DateTime)),
        Column::new("error", &t!("jobs-jobs-error")).min(120).grow(),
        Column::new("actions", "").min(110),
    ]
}

/// "2 of 5": runs so far of the runs the job gets.
fn runs(j: &Job) -> String {
    format!("{} of {}", j.attempts, j.max_attempts)
}

/// A moment in the reader's format.
fn moment(s: &str) -> String {
    dates::time(s, &env()).unwrap_or_else(|| s.to_string())
}

/// When a job finished, or else when it is due.
fn when(j: &Job) -> String {
    match j.done_at.as_deref() {
        Some(done) => moment(done),
        None => moment(&j.run_at),
    }
}

/// The same moment in full, with its zone, for the tooltip.
fn when_full(j: &Job) -> String {
    let raw = j.done_at.clone().unwrap_or_else(|| j.run_at.clone());
    dates::full(&raw).unwrap_or_else(|| raw.clone())
}

/// The payload, written out for the panel (a job without data says so).
fn payload(j: &Job) -> String {
    if j.payload.is_null() {
        return "none".into();
    }
    serde_json::to_string_pretty(&j.payload).unwrap_or_default()
}

/// The action a job in this state offers: (key, label), if any.
pub fn action_for(state: &str) -> Option<(&'static str, String)> {
    match state {
        "failed" | "cancelled" => Some(("retry", t!("jobs-jobs-retry"))),
        "queued" => Some(("cancel", t!("jobs-jobs-cancel"))),
        _ => None,
    }
}

/// A button for the action of a job, in its row.
#[component]
fn ActionCell(id: String, state: String, on_action: EventHandler<(String, String)>) -> Element {
    let Some((key, label)) = action_for(&state) else {
        return rsx! { span { class: "dimmed", "—" } };
    };
    rsx! {
        button {
            class: "btn btn-light btn-sm",
            r#type: "button",
            "data-testid": "job-{key}",
            onclick: move |_| on_action.call((key.to_string(), id.clone())),
            "{label}"
        }
    }
}

/// What the right panel says about a job.
fn details(j: &Job, state: &str, runs: &str) -> Vec<(String, String)> {
    let error = j.error.clone().unwrap_or_default();
    let finished = j.done_at.as_deref().map(|at| isolate(&moment(at)));
    vec![
        (t!("common-status"), state.to_string()),
        (t!("jobs-jobs-runs"), runs.to_string()),
        (t!("jobs-jobs-version"), j.version.to_string()),
        (t!("jobs-jobs-due"), isolate(&moment(&j.run_at))),
        (
            t!("jobs-jobs-finished"),
            finished.unwrap_or_else(|| "—".into()),
        ),
        (
            t!("jobs-jobs-error"),
            if error.is_empty() {
                "—".into()
            } else {
                error
            },
        ),
        (t!("jobs-jobs-payload"), payload(j)),
        (t!("jobs-jobs-job-id"), j.id.clone()),
    ]
}

fn row(j: &Job, on_action: EventHandler<(String, String)>) -> Row {
    let (id, name, state) = (j.id.clone(), j.name.clone(), j.state.clone());
    let (error, when, runs) = (j.error.clone().unwrap_or_default(), when(j), runs(j));
    let shown = (id.clone(), name.clone(), state.clone(), error.clone());
    Row {
        id: id.clone(),
        cells: vec![
            rsx! { span { style: "font-weight:500", "{shown.1}" } },
            rsx! { StatusBadge { code: shown.2.clone(), testid: "job-state" } },
            rsx! { span { class: "num", "{runs}" } },
            rsx! { span { class: "dimmed", MomentText { first: when.clone() } } },
            rsx! { span { class: "dimmed", "{shown.3}" } },
            rsx! { ActionCell { id: shown.0.clone(), state: shown.2.clone(), on_action } },
        ],
        text: vec![
            name.clone(),
            label_of(&state).text,
            runs.clone(),
            when_full(j),
            error.clone(),
            String::new(),
        ],
        title: name,
        shown: vec![],
        details: details(j, &state, &runs),
        open: None,
        changes: vec![],
    }
}

pub fn rows(jobs: &[Job], on_action: EventHandler<(String, String)>) -> Vec<Row> {
    jobs.iter().map(|j| row(j, on_action)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn job(state: &str) -> Job {
        Job {
            id: "j1".into(),
            name: "webhook.send".into(),
            version: 1,
            state: state.into(),
            attempts: 2,
            max_attempts: 5,
            run_at: "2026-11-25T10:00:00Z".into(),
            done_at: None,
            error: None,
            payload: json!({"url": "https://example.org"}),
        }
    }

    #[test]
    fn a_failed_or_cancelled_job_offers_retry_a_queued_one_cancel_the_rest_nothing() {
        assert_eq!(action_for("failed"), Some(("retry", "Retry".to_string())));
        assert_eq!(
            action_for("cancelled"),
            Some(("retry", "Retry".to_string()))
        );
        assert_eq!(action_for("queued"), Some(("cancel", "Cancel".to_string())));
        assert_eq!(action_for("running"), None);
        assert_eq!(action_for("done"), None);
    }

    #[test]
    fn runs_and_the_time_are_worded_for_people() {
        assert_eq!(runs(&job("queued")), "2 of 5");
        let mut done = job("done");
        done.done_at = Some("2026-11-25T10:05:00Z".into());
        assert_ne!(
            when(&done),
            when(&job("queued")),
            "finished time, else due time"
        );
        done.payload = Value::Null;
        assert_eq!(payload(&done), "none");
    }

    #[test]
    fn the_payload_is_written_out_for_the_panel() {
        assert!(payload(&job("failed")).contains("\"url\": \"https://example.org\""));
    }
}
