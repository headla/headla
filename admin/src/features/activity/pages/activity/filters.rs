//! The activity table's filters: action, collection, person and days.

use crate::app::state::AppState;
use crate::components::{icons, label_of, DateRangeInput, Opt, Select};
use crate::features::activity::api::Filter;
use crate::features::users::api as users_api;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// A select of (value, label) with an "any" entry first.
#[component]
fn Pick(
    label: String,
    testid: String,
    any: String,
    value: String,
    options: Vec<(String, String)>,
    on_pick: EventHandler<String>,
) -> Element {
    let all: Vec<Opt> = std::iter::once(Opt::new("", any))
        .chain(options.iter().map(|(v, l)| Opt::new(v, l)))
        .collect();
    rsx! {
        Select { value, options: all, aria_label: "{label}", testid: "{testid}", class: "w-150", onchange: on_pick }
    }
}

/// (value, label) pairs of a select.
type Choices = Vec<(String, String)>;

/// The people and collections to choose from.
fn use_choices(st: AppState) -> (Choices, Choices) {
    let users = use_resource(move || users_api::to_name(st));
    let who = users
        .read()
        .clone()
        .unwrap_or_default()
        .iter()
        .map(|u| (u.id.clone(), crate::features::users::address_of(u)))
        .collect();
    let mut colls: Vec<(String, String)> = st
        .schema
        .read()
        .as_ref()
        .map(|s| {
            s.collections
                .iter()
                .map(|c| (c.name.clone(), c.title()))
                .collect()
        })
        .unwrap_or_default();
    colls.extend(
        [
            ("users", t!("common-users")),
            ("roles", t!("common-roles")),
            ("collections", t!("common-data-model")),
        ]
        .map(|(v, l)| (v.to_string(), l.to_string())),
    );
    (who, colls)
}

#[component]
pub fn FilterBar(filter: Signal<Filter>, page: Signal<usize>) -> Element {
    let st = use_context::<AppState>();
    let (mut filter, mut page) = (filter, page);
    let (who, colls) = use_choices(st);
    // On a phone the filters fold behind one "Filter" button, so they do not take four rows above the list (issue #341).
    let mut open = use_signal(|| false);
    let f = filter();
    let set_count = [
        !f.action.is_empty(),
        !f.collection.is_empty(),
        !f.user.is_empty(),
        !f.from.is_empty() || !f.to.is_empty(),
    ]
    .iter()
    .filter(|on| **on)
    .count();
    let mut set = move |change: Box<dyn FnOnce(&mut Filter)>| {
        change(&mut filter.write());
        page.set(1);
    };
    // The same readable labels as the badges of the list: one label map.
    let actions: Vec<(String, String)> = headla_core::ACTIONS
        .iter()
        .map(|a| (a.to_string(), label_of(a).text))
        .collect();
    rsx! {
        button { class: "btn btn-default filters-fold", r#type: "button", "aria-expanded": "{open}", "aria-controls": "activity-filters",
            "data-testid": "activity-filters-toggle", onclick: move |_| open.toggle(),
            {icons::icon("funnel", 16)}
            if set_count > 0 { {t!("activity-activity-filter-count", count = set_count)} } else { {t!("activity-activity-filter")} }
        }
        div { id: "activity-filters", class: if open() { "dt-filters foldable open" } else { "dt-filters foldable" }, "data-testid": "activity-filters",
            Pick { label: t!("common-action"), testid: "filter-action", any: t!("activity-activity-any-action"), value: f.action.clone(), options: actions,
                on_pick: move |v: String| set(Box::new(move |f| f.action = v)) }
            Pick { label: t!("common-collection"), testid: "filter-collection", any: t!("activity-activity-any-collection"), value: f.collection.clone(), options: colls,
                on_pick: move |v: String| set(Box::new(move |f| f.collection = v)) }
            Pick { label: t!("activity-activity-person"), testid: "filter-user", any: t!("activity-activity-anyone"), value: f.user.clone(), options: who,
                on_pick: move |v: String| set(Box::new(move |f| f.user = v)) }
            // The days under a visible label, "When", as the column of the list is named (issue #342).
            div { class: "filter-when", "data-testid": "filter-when", "data-align-row-end": "",
                // The label names the zone the days are days of, the zone of every time in the list (review 2 of issue #109).
                span { class: "filter-when-label", "aria-hidden": "true", "data-testid": "filter-when-label",
                    {t!("activity-activity-when-in", zone = isolate(&crate::i18n::zone::short_name()))} }
                DateRangeInput {
                    from: f.from.clone(),
                    to: f.to.clone(),
                    aria_label: t!("activity-activity-when-in", zone = isolate(&crate::i18n::zone::short_name())),
                    testid: "filter",
                    onchange: move |(from, to): (String, String)| {
                        set(Box::new(move |f| {
                            f.from = from;
                            f.to = to;
                        }));
                    },
                }
            }
        }
    }
}
