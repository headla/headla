//! The activity table with its server-side paging and sorting, used by the
//! Activity page and by a user's Activity tab.

use super::columns::columns;
use super::filters::FilterBar;
use super::rows;
use super::who::named_by;
use crate::app::state::AppState;
use crate::components::data_table::{use_table, DataTable, Paging, Table};
use crate::components::ErrorAlert;
use crate::features::activity::api as activity_api;
use crate::features::activity::api::Filter;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::activity::Entry;
use headla_wire::tokens::ApiToken;
use headla_wire::users::User;

/// Rows per page until the user picks another size.
const PER_PAGE: usize = 25;

/// What to load: the pinned filter (a user's page pins the person) plus,
/// when `filters` is set, what the visitor picks in the toolbar.
#[component]
pub fn ActivityList(
    #[props(default)] pinned: Filter,
    #[props(default = true)] filters: bool,
    #[props(default = "activity".to_string())] list: String,
    #[props(default = t!("activity-activity-nothing-has-happened-yet").to_string())] empty: String,
) -> Element {
    let st = use_context::<AppState>();
    // The table's state is keyed by the column keys, which do not change with the widths of the rows.
    let table = use_table(&list, &columns(&[]), PER_PAGE);
    let chosen = use_signal(Filter::default);
    let data = use_resource(move || {
        let filter = chosen().merged(&pinned);
        async move {
            let _ = (st.version)();
            let (size, page) = ((table.size)(), (table.page)());
            let sort = table.sort_param();
            let entries =
                activity_api::page(st, size + 1, (page - 1) * size, sort, &filter).await?;
            let (users, tokens) = named_by(st, &entries).await;
            Ok::<(Vec<Entry>, Option<Vec<User>>, Vec<ApiToken>), String>((entries, users, tokens))
        }
    });
    // Until the data is in, the table shows grey rows in the same columns (no page swap).
    let (entries, users, tokens, loading) = match &*data.read() {
        None => (vec![], None, vec![], true),
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((r, u, k))) => (r.clone(), u.clone(), k.clone(), false),
    };
    rsx! { ActivityTable { table, entries, users, tokens, empty, loading, toolbar: filters.then_some(chosen) } }
}

/// The table itself, once the entries are in.
#[component]
fn ActivityTable(
    table: Table,
    entries: Vec<Entry>,
    #[props(!optional)] users: Option<Vec<User>>,
    tokens: Vec<ApiToken>,
    empty: String,
    loading: bool,
    toolbar: Option<Signal<Filter>>,
) -> Element {
    let st = use_context::<AppState>();
    let (size, page) = ((table.size)(), (table.page)());
    let mut entries = entries;
    let more = entries.len() > size;
    entries.truncate(size);
    let actions: Vec<String> = entries.iter().map(|a| a.action.clone()).collect();
    let columns = columns(&actions);
    // The API pages without counting: one extra row tells whether a next page exists.
    let total = (page - 1) * size + entries.len() + usize::from(more);
    let (mut page_sig, mut size_sig) = (table.page, table.size);
    let bar = match toolbar {
        Some(filter) => rsx! { FilterBar { filter, page: table.page } },
        None => rsx! {},
    };
    rsx! {
        DataTable {
            table,
            columns,
            rows: rows::rows(&entries, users.as_deref(), &tokens, st.schema.read().as_ref()),
            loading,
            // A log entry shows what changed in the right panel; the item it names is one step further, in the panel.
            direct: false,
            noun: t!("activity-activity-noun-entry"),
            nouns: t!("activity-activity-nouns-entries"),
            empty,
            testid: "{table.list}-table",
            row_testid: "{table.list}-row",
            total,
            toolbar: bar,
            paging: Paging {
                page,
                size,
                total,
                on_page: EventHandler::new(move |p| page_sig.set(p)),
                on_size: EventHandler::new(move |n| {
                    size_sig.set(n);
                    page_sig.set(1);
                }),
            },
        }
    }
}
