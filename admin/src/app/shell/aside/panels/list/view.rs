//! The right panel on a list page: the selected row, or what the page is about.

use crate::app::state::AppState;
use crate::components::data_table::Change;
use crate::components::icons;
use crate::features::{access, activity, auth, automations, items, jobs, model, users};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// What to say while no row is selected (only list pages have this panel).
fn hint(route: &Route) -> String {
    match route {
        Route::Items(items::Route::List(_)) => {
            t!("shell-list-click-row-to-see-its")
        }
        Route::Users(users::Route::List) => {
            t!("shell-list-click-person-to-see-their")
        }
        Route::Access(access::Route::Roles(_)) => t!("shell-list-click-role-to-see-its"),
        Route::Activity(activity::Route::Log) => {
            t!("shell-list-click-entry-to-see-who")
        }
        _ => t!("shell-list-click-row-to-see-its-2"),
    }
}

/// The name of the page an entry links to, on its button: "Open user", "Open role" ... (the button names what it opens).
fn open_label(route: &Route) -> String {
    match route {
        Route::Users(users::Route::User(_)) => t!("shell-list-open-user"),
        Route::Access(access::Route::Roles(_)) => t!("shell-list-open-role"),
        Route::Model(model::Route::Collection(_)) => t!("shell-list-open-collection"),
        Route::Items(items::Route::Edit(_, _)) => t!("shell-list-open-item"),
        Route::Files(_) => t!("shell-list-open-files"),
        Route::Auth(auth::Route::Tokens) => t!("shell-list-open-tokens"),
        Route::Jobs(jobs::Route::Queue) => t!("shell-list-open-queue"),
        Route::Automations(automations::Route::Webhook(_)) => t!("shell-list-open-webhook"),
        _ => t!("common-open"),
    }
}

/// A field named by a label is a word and reads as text; a field named by the key the data stores reads in the code face.
fn field_class(change: &Change) -> &'static str {
    if change.label {
        "change-field"
    } else {
        "change-field mono"
    }
}

/// What a changed field is called: the name it was given, else its key read as words.
fn field_name(change: &Change) -> String {
    let words = || headla_core::title_case(&change.field);
    change.name.clone().unwrap_or_else(words)
}

/// One changed field: its value before and after. The field is named by its label, not its key.
#[component]
fn ChangeRow(change: Change) -> Element {
    let c = change;
    rsx! {
        div { class: "change", "data-testid": "change-{c.field}",
            div { class: field_class(&c), "{field_name(&c)}" }
            // A field that had no value before has nothing to show on that side (a new entry).
            if !c.fresh {
                div { class: "change-before", "data-testid": "change-before-{c.field}",
                    span { class: "change-tag", {t!("shell-list-before")} }
                    span { class: "change-value", "{c.before}" }
                }
            }
            div { class: "change-after", "data-testid": "change-after-{c.field}",
                span { class: "change-tag", {t!("shell-list-after")} }
                span { class: "change-value", "{c.after}" }
            }
        }
    }
}

/// The changed fields of an entry; the system bookkeeping ones come last,
/// folded away under "System fields".
#[component]
fn Changes(changes: Vec<Change>) -> Element {
    let (system, own): (Vec<Change>, Vec<Change>) = changes.into_iter().partition(|c| c.system);
    rsx! {
        section { class: "aside-changes", "data-testid": "aside-changes",
            h3 { class: "aside-heading", {t!("shell-list-changes")} }
            for c in own { ChangeRow { key: "{c.field}", change: c } }
            if !system.is_empty() {
                details { class: "system-fields", "data-testid": "system-fields",
                    summary { {t!("shell-list-system-fields", len = system.len())} }
                    div { class: "aside-changes",
                        for c in system { ChangeRow { key: "{c.field}", change: c } }
                    }
                }
            }
        }
    }
}

/// The panel of a list: the selected row, or the hint to select one.
#[component]
pub fn ListAside(route: Route) -> Element {
    let st = use_context::<AppState>();
    if st.active.read().is_none() {
        return rsx! { p { class: "dimmed", "data-testid": "aside-hint", "{hint(&route)}" } };
    }
    rsx! { SelectedRow {} }
}

/// The selected row of whatever list the page has: its title, its facts, what changed and the button to its page. One component
/// for every list, so a page that has a list and a panel of its own (a person's Activity tab) shows a row the same way (issue #512).
#[component]
pub fn SelectedRow() -> Element {
    let st = use_context::<AppState>();
    let active = st.active.read().clone();
    let Some(row) = active else {
        return rsx! {};
    };
    rsx! {
        div { class: "stack", "data-testid": "aside-selection",
            // The title of the row is the panel's own title (`Aside`), so it is not said twice.
            div { class: "aside-summary",
                dl { class: "kv aside-kv",
                    for (i, (label, value)) in row.details.iter().enumerate() {
                        dt { key: "{label}-k", "{label}" }
                        dd {
                            // The format of the field, as the table shows it, when the row has one; else the text.
                            match row.shown.get(i) {
                                Some(look) => rsx! { {look.clone()} },
                                None => rsx! { "{value}" },
                            }
                        }
                    }
                }
            }
            if !row.changes.is_empty() { Changes { changes: row.changes.clone() } }
            // No button to the page that is already open (a person's own Activity tab).
            if let Some(target) = row.open.clone().filter(|t| *t != st.route()) {
                {
                    let label = open_label(&target);
                    rsx! {
                        button { class: "btn btn-default aside-link", r#type: "button", "data-testid": "aside-open",
                            onclick: move |_| { st.close_aside(); st.navigate(target.clone()); },
                            {icons::icon("arrow-right", 16)} "{label}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::files;

    #[test]
    fn every_list_has_a_hint_and_users_are_told_how_to_open_one() {
        for r in [
            Route::Items(items::Route::List("a".into())),
            Route::Users(users::Route::List),
            Route::Access(access::Route::Roles(None)),
            Route::Activity(activity::Route::Log),
            Route::Model(model::Route::Index),
        ] {
            assert!(!hint(&r).is_empty());
        }
        assert!(hint(&Route::Items(items::Route::List("a".into()))).contains("Enter"));
        assert!(hint(&Route::Users(users::Route::List)).contains("their page"));
    }

    fn change(field: &str, label: bool) -> Change {
        Change {
            field: field.into(),
            name: None,
            before: "a".into(),
            after: "b".into(),
            system: false,
            label,
            fresh: false,
        }
    }

    // A label reads as text in any language, also one without capitals; a stored key reads in the code face (issue #425).
    #[test]
    fn a_label_reads_as_text_and_a_key_in_the_code_face_in_every_language() {
        crate::i18n::set_language("ar");
        let arabic = field_class(&change(&t!("activity-activity-rename-name"), true));
        crate::i18n::set_language("en");
        assert_eq!(arabic, "change-field");
        assert_eq!(field_class(&change("الاسم", true)), "change-field");
        assert_eq!(field_class(&change("Title", false)), "change-field mono");
        assert_eq!(field_class(&change("title", false)), "change-field mono");
        // The name it was given comes first (issue #1740).
        let mut url = change("url", true);
        assert_eq!(field_name(&url), "Url");
        url.name = Some("URL".into());
        assert_eq!(field_name(&url), "URL");
    }

    // The button of a file says where it leads: the page of an article is an item's, a file's details are in the library (issue #2026).
    #[test]
    fn the_button_of_a_file_says_it_opens_in_files_and_that_of_an_article_says_item() {
        let file = Route::Files(files::Route::File(7));
        let article = Route::Items(items::Route::Edit("articles".into(), 7.into()));
        assert_eq!(open_label(&file), "Open in Files");
        assert_eq!(open_label(&article), "Open item");
    }
}
