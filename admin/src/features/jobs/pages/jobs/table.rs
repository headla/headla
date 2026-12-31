//! The jobs table with its filters, paging and the two actions.

use super::{rows, tabs};
use crate::app::state::AppState;
use crate::components::data_table::{use_table, BulkAction, DataTable};
use crate::components::{icons, ErrorAlert, Tabs};
use crate::features::jobs::api as jobs_api;
use crate::i18n::t;
use dioxus::prelude::*;

/// Rows per page until the user picks another size.
const PER_PAGE: usize = 25;

/// Do `action` (`retry` or `cancel`) on each of `ids`; say how many worked.
fn act(st: AppState, action: String, ids: Vec<String>) {
    spawn(async move {
        let (mut done, mut last_error) = (0, None);
        for id in &ids {
            let result = if action == "retry" {
                jobs_api::retry(st, id).await
            } else {
                jobs_api::cancel(st, id).await
            };
            match result {
                Ok(_) => done += 1,
                Err(e) => last_error = Some(e),
            }
        }
        if done > 0 {
            let message = if action == "retry" {
                t!("jobs-table-queued-again", count = done)
            } else {
                t!("jobs-table-cancelled", count = done)
            };
            st.notify(message, false);
            st.bump();
        }
        if let Some(e) = last_error {
            st.notify(e, true);
        }
    });
}

/// The search box that narrows the list to one kind of job: the same box, icon and words as the search of every other list (issue #341).
#[component]
fn NameFilter(name: Signal<String>, page: Signal<usize>) -> Element {
    let (mut name, mut page) = (name, page);
    rsx! {
        div { class: "input-icon list-search", "data-testid": "jobs-filters",
            {icons::icon("search", 16)}
            input {
                class: "input",
                r#type: "search",
                placeholder: t!("jobs-jobs-search"),
                "aria-label": t!("jobs-jobs-search"),
                "data-testid": "filter-job-name",
                value: "{name}",
                oninput: move |e| { name.set(e.value()); page.set(1); },
            }
        }
    }
}

#[component]
pub fn JobTable(tick: Signal<u32>) -> Element {
    let st = use_context::<AppState>();
    let columns = rows::columns();
    let table = use_table("jobs", &columns, PER_PAGE);
    let state = use_signal(|| "all".to_string());
    let name = use_signal(String::new);
    let data = use_resource(move || async move {
        let _ = ((st.version)(), tick());
        let (size, page) = ((table.size)(), (table.page)());
        let wanted = if state() == "all" {
            String::new()
        } else {
            state()
        };
        jobs_api::page(st, &wanted, &name(), size, (page - 1) * size).await
    });
    let (jobs, total, loading) = match &*data.read() {
        None => (vec![], 0, true),
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((j, t))) => (j.clone(), *t, false),
    };
    let on_action =
        EventHandler::new(move |(action, id): (String, String)| act(st, action, vec![id]));
    rsx! {
        Tabs { tabs: tabs(), active: state }
        DataTable {
            table,
            columns,
            rows: rows::rows(&jobs, on_action),
            loading,
            selectable: true,
            blank: name.read().trim().is_empty(),
            bulk: vec![BulkAction::new("retry", &t!("common-retry")), BulkAction::new("cancel", &t!("common-cancel")).danger()],
            on_bulk: move |(action, ids): (String, Vec<String>)| act(st, action, ids),
            noun: t!("jobs-jobs-noun-job"),
            nouns: t!("jobs-jobs-nouns-jobs"),
            empty: t!("jobs-jobs-no-jobs-here-jobs-show"),
            testid: "jobs-table",
            row_testid: "job-row",
            total,
            toolbar: rsx! { NameFilter { name, page: table.page } },
            paging: table.paging(total),
        }
    }
}
