//! The latest deliveries of a webhook: when, which event, which attempt, how it ended (the status of the receiver and why a failure
//! failed). Newest first.

use crate::components::{MomentText, StatusBadge};
use crate::i18n::{dates, env, t};
use dioxus::prelude::*;
use headla_wire::automations::Delivery;

/// The badge code of a delivery status: `ok` is done, `retry` is shown as retried, `failed` stays failed.
pub fn badge_of(status: &str) -> &'static str {
    match status {
        "ok" => "done",
        "retry" => "retry",
        _ => "failed",
    }
}

/// What a delivery was about, as a short line: `articles 7`, or the event alone for a test.
pub fn about(d: &Delivery) -> String {
    match (&d.collection, &d.item) {
        (Some(c), Some(i)) => format!("{c} {i}"),
        _ => String::new(),
    }
}

/// The receiver's answer and the reason, as a short line.
pub fn result_text(d: &Delivery) -> String {
    match (d.http_status, &d.error) {
        (Some(s), Some(e)) => format!("{s} · {e}"),
        (Some(s), None) => s.to_string(),
        (None, Some(e)) => e.clone(),
        (None, None) => String::new(),
    }
}

fn moment(at: &str) -> String {
    dates::time(at, &env()).unwrap_or_else(|| at.to_string())
}

#[component]
pub fn Deliveries(list: Vec<Delivery>) -> Element {
    if list.is_empty() {
        return rsx! { p { class: "dimmed", "data-testid": "deliveries-empty", {t!("automations-webhook-no-deliveries-yet")} } };
    }
    rsx! {
        div { class: "table-wrap", style: "overflow-x:auto",
            table { class: "table", "data-testid": "deliveries-table",
                thead { tr {
                    th { {t!("automations-webhook-when")} }
                    th { {t!("automations-webhook-event")} }
                    th { {t!("automations-webhook-item")} }
                    th { {t!("automations-webhook-attempt")} }
                    th { {t!("common-status")} }
                    th { {t!("automations-webhook-answer")} }
                    th { {t!("automations-webhook-took")} }
                } }
                tbody {
                    for d in list.iter() {
                        tr { key: "{d.id}", "data-testid": "delivery-row", "data-status": "{d.status}",
                            td { MomentText { first: moment(&d.at) } }
                            td { class: "mono", "{d.event}" }
                            td { "{about(d)}" }
                            td { class: "num", "{d.attempt}" }
                            td { StatusBadge { code: badge_of(&d.status).to_string() } }
                            td { "{result_text(d)}" }
                            td { class: "num", {t!("automations-webhook-milliseconds", ms = d.duration_ms)} }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delivery(status: &str, http: Option<u16>, error: Option<&str>) -> Delivery {
        Delivery {
            event: "item.created".into(),
            collection: Some("articles".into()),
            item: Some("7".into()),
            status: status.into(),
            http_status: http,
            error: error.map(String::from),
            ..Delivery::default()
        }
    }

    #[test]
    fn a_status_has_a_badge_and_unknown_ones_read_as_failed() {
        assert_eq!(
            ["ok", "retry", "failed", "other"].map(badge_of),
            ["done", "retry", "failed", "failed"]
        );
    }

    #[test]
    fn the_answer_line_has_the_status_and_the_reason() {
        assert_eq!(result_text(&delivery("ok", Some(204), None)), "204");
        assert_eq!(
            result_text(&delivery(
                "failed",
                Some(500),
                Some("the receiver answered 500")
            )),
            "500 · the receiver answered 500"
        );
        assert_eq!(
            result_text(&delivery("failed", None, Some("connection refused"))),
            "connection refused"
        );
        assert_eq!(about(&delivery("ok", None, None)), "articles 7");
        assert_eq!(about(&Delivery::default()), "");
    }
}
