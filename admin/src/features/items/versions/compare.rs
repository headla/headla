//! One version of an item side by side with the item now: every field with its value in both, the ones that differ marked in words (colour is never
//! the only sign), and "Restore this version", which asks first and puts the fields back as a new version, so nothing is lost. Restore is
//! only for a person who may change the item (issue #545).

use super::api;
use super::history::moment;
use crate::app::state::Rights;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::{Confirm, ErrorAlert, Loader, Modal, MomentText};
use crate::features::items::api as items_api;
use crate::features::items::pages::item::to_text;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::items::revisions::{compare, FieldDiff};
use headla_core::Key;
use headla_wire::versions::Revision;
use serde_json::Value;

/// The rows of the comparison: the fields the collection has (not the key), with their values as the form writes them.
pub fn rows(
    info: &CollectionInfo,
    revision: &Revision,
    now: &Value,
) -> Vec<(String, String, String, bool)> {
    compare(&revision.data, now)
        .into_iter()
        .filter(|d| d.field != "id")
        .filter_map(|d: FieldDiff| {
            let f = info.fields.iter().find(|f| f.field == d.field)?;
            Some((
                f.title(),
                to_text(f, &d.left),
                to_text(f, &d.right),
                d.changed,
            ))
        })
        .collect()
}

/// Put the version back: the item behind the form and the lists are read again, and the dialog closes.
fn restore(st: AppState, coll: String, id: Key, version: i64, on_close: EventHandler<()>) {
    spawn(async move {
        match api::restore(st, &coll, id, version).await {
            Ok(_) => {
                st.notify(t!("items-versions-restored", n = version), false);
                let mut reload = st.item_reload;
                reload.set(reload() + 1);
                st.bump();
                on_close.call(());
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[component]
pub fn CompareDialog(
    collection: String,
    id: Key,
    version: i64,
    on_close: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let mut confirming = use_signal(|| false);
    let info = st
        .schema
        .read()
        .as_ref()
        .and_then(|s| s.collection(&collection).cloned());
    let coll = collection.clone();
    let loaded = use_resource(move || {
        let coll = coll.clone();
        async move {
            let revision = api::revision(st, &coll, id, version).await?;
            let now = items_api::one(st, &coll, Some(id)).await?;
            Ok::<_, String>((revision, Value::Object(now.0)))
        }
    });
    let state = loaded.read().clone();
    let (Some(info), Some(state)) = (info, state) else {
        return rsx! { Modal { title: t!("items-versions-version", n = version), on_close, testid: "compare", Loader {} } };
    };
    let may_restore = Rights::of(&st, &collection).change;
    let body = match state {
        Err(e) => rsx! { ErrorAlert { text: e } },
        Ok((revision, now)) => {
            rsx! { Comparison { info, revision, now, version, may_restore, on_close, on_restore: move |_| confirming.set(true) } }
        }
    };
    rsx! {
        Modal { title: t!("items-versions-version", n = version), on_close, testid: "compare", {body} }
        if confirming() {
            Confirm {
                title: t!("items-versions-restore-question", n = version),
                text: t!("items-versions-restore-text", n = version),
                confirm_label: t!("items-versions-restore-this-version"),
                on_confirm: move |_| { confirming.set(false); restore(st, collection.clone(), id, version, on_close); },
                on_close: move |_| confirming.set(false),
            }
        }
    }
}

/// Restore under the comparison: `None` for a person who may not change the item (`may_restore`), else whether it is enabled: a version that
/// differs from the item now (`any`) can be put back (issue #545).
fn restore_button(may_restore: bool, any: bool) -> Option<bool> {
    may_restore.then_some(any)
}

/// The table of the comparison and the buttons under it: Close, and Restore for a person who may change the item.
#[component]
fn Comparison(
    info: CollectionInfo,
    revision: Revision,
    now: Value,
    version: i64,
    may_restore: bool,
    on_close: EventHandler<()>,
    on_restore: EventHandler<()>,
) -> Element {
    let table = rows(&info, &revision, &now);
    let any = table.iter().any(|r| r.3);
    rsx! {
        p { class: "dimmed small", "data-testid": "compare-when", MomentText { first: moment(&revision.created_at) } }
        div { class: "table-wrap",
            table { class: "table compare", "data-testid": "compare-table",
                thead { tr {
                    th { scope: "col", {t!("items-versions-field")} }
                    th { scope: "col", {t!("items-versions-version", n = version)} }
                    th { scope: "col", {t!("items-versions-now")} }
                    th { scope: "col", {t!("items-versions-difference")} }
                } }
                tbody {
                    for (name, left, right, differs) in table.iter() {
                        tr { key: "{name}", class: if *differs { "changed" } else { "" },
                            th { scope: "row", "{name}" }
                            td { "{left}" }
                            td { "{right}" }
                            td { if *differs { {t!("items-versions-differs")} } else { {t!("items-versions-same")} } }
                        }
                    }
                }
            }
        }
        if !any { p { class: "dimmed small", {t!("items-versions-same-as-now")} } }
        div { class: "modal-foot",
            button { class: "btn btn-default", r#type: "button", "data-testid": "compare-close", onclick: move |_| on_close.call(()), {t!("common-close")} }
            if let Some(enabled) = restore_button(may_restore, any) {
                button { class: "btn btn-filled", r#type: "button", disabled: !enabled, "data-testid": "restore-version", onclick: move |_| on_restore.call(()),
                    {t!("items-versions-restore-this-version")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info() -> CollectionInfo {
        CollectionInfo::of_text("posts", &["id", "title", "slug"])
    }

    #[test]
    fn a_row_is_a_field_of_the_collection_with_both_values_and_whether_they_differ() {
        let revision = Revision {
            data: json!({"id": 1, "title": "Old", "slug": "same", "hidden": "x"}),
            ..Revision::default()
        };
        let now = json!({"id": 1, "title": "New", "slug": "same"});
        let table = rows(&info(), &revision, &now);
        let seen: Vec<(&str, &str, &str, bool)> = table
            .iter()
            .map(|r| (r.0.as_str(), r.1.as_str(), r.2.as_str(), r.3))
            .collect();
        assert_eq!(
            seen,
            [
                ("Title", "Old", "New", true),
                ("Slug", "same", "same", false)
            ]
        );
    }

    // The closest test is the one above; it cannot be extended, because it reads the rows of the table and not the buttons under it.
    #[test]
    fn restore_is_offered_only_to_a_person_who_may_change_the_item() {
        assert_eq!(restore_button(false, true), None, "one who may only read");
        assert_eq!(restore_button(false, false), None);
        assert_eq!(restore_button(true, true), Some(true), "enabled");
        assert_eq!(
            restore_button(true, false),
            Some(false),
            "drawn and disabled: the version is the item now"
        );
    }
}
