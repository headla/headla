//! The history of an item in the right panel: its versions, newest first (who made each, when, which fields changed), and a button on each that
//! opens the comparison with the item now. The server shows the versions only to a person who may change the item, so the panel draws
//! the section for no one else (issue #1554), and a refusal leaves it out: a section that only says "no" is noise. Restore is drawn only with the
//! right to change (issue #545).

use super::api;
use super::compare::CompareDialog;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::{Loader, MomentText};
use crate::features::items::known_rights;
use crate::features::users::{api as users_api, called};
use crate::i18n::{dates, env, t};
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::users::User;
use headla_wire::versions::Revision;

/// How many versions the panel lists.
const LISTED: usize = 20;

/// "24 Nov 2026 at 09:30" for a moment, as the reader writes it.
pub fn moment(iso: &str) -> String {
    dates::time(iso, &env()).unwrap_or_else(|| iso.to_string())
}

/// Who made a version, as the list of people calls them, or a word for "unknown" when it names nobody.
pub fn who(users: &[User], r: &Revision) -> String {
    match r.user.as_deref() {
        Some(id) => called(users, id),
        None => t!("items-versions-unknown-person"),
    }
}

/// The labels of the fields in `data`, as the form calls them (a key the schema lacks is read as words): a key such as `date_updated`
/// is never shown.
pub fn labels_of(data: &serde_json::Value, info: Option<&CollectionInfo>) -> Vec<String> {
    let found = |k: &str| info.and_then(|i| i.fields.iter().find(|f| f.field == k));
    let object = data.as_object().into_iter().flatten();
    object
        .map(|(k, _)| found(k).map_or_else(|| headla_core::title_case(k), |f| f.title()))
        .collect()
}

/// The labels of the fields a version changed (the first few).
pub fn changed(r: &Revision, info: Option<&CollectionInfo>) -> String {
    let names = labels_of(&r.after, info);
    match names.len() {
        0 => t!("items-versions-nothing-changed"),
        n if n <= 4 => names.join(", "),
        n => format!("{}, … ({n})", names[..3].join(", ")),
    }
}

/// `rights` are those on the item, with the version of the data they were read at: the list is asked for only when they are of now (issue #1554).
#[component]
pub fn Versions(collection: String, id: Key, rights: Signal<known_rights::Read<u64>>) -> Element {
    let st = use_context::<AppState>();
    let mut open = use_signal(|| None::<i64>);
    let list = super::use_list(&collection, rights, move |coll| async move {
        api::revisions(st, &coll, id, LISTED).await
    });
    let users = use_resource(move || users_api::to_name(st));
    // The versions wait for the people, so nobody is called by a wrong name first (issue #1957).
    let people = users.read().clone();
    let state = people.as_ref().and_then(|_| list.read().clone());
    let people = people.unwrap_or_default();
    let schema = st.schema.read().clone().unwrap_or_default();
    let info = schema.collection(&collection);
    let body = match state {
        None => rsx! { Loader {} },
        Some(Err(_)) => return rsx! {},
        Some(Ok(all)) if all.is_empty() => {
            rsx! { p { class: "dimmed small", {t!("items-versions-none-yet")} } }
        }
        Some(Ok(all)) => rsx! {
            ul { class: "versions-list", "data-testid": "versions-list",
                for r in all.iter() {
                    li { key: "{r.id}",
                        button {
                            class: "version-btn", r#type: "button", "data-testid": "version-{r.version}",
                            "aria-label": t!("items-versions-compare-version", n = r.version),
                            onclick: { let v = r.version; move |_| open.set(Some(v)) },
                            span { class: "version-n", {t!("items-versions-version", n = r.version)} }
                            span { class: "dimmed small version-by",
                                span { class: "version-parts",
                                    span { "{who(&people, r)}" }
                                    span { class: "version-when", MomentText { first: moment(&r.created_at) } }
                                }
                            }
                            span { class: "dimmed small", "{changed(r, info)}" }
                        }
                    }
                }
            }
        },
    };
    rsx! {
        section { class: "aside-section", "data-testid": "aside-versions",
            h3 { class: "aside-heading", {t!("items-versions-versions")} }
            {body}
        }
        if let Some(version) = open() {
            CompareDialog { collection: collection.clone(), id, version, on_close: move |_| open.set(None) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::FieldInfo;
    use serde_json::json;

    fn revision(after: serde_json::Value, user: Option<&str>) -> Revision {
        Revision {
            id: 1,
            version: 2,
            action: "update".into(),
            user: user.map(String::from),
            after,
            ..Revision::default()
        }
    }

    #[test]
    fn the_changed_fields_are_named_and_a_long_list_is_cut() {
        let info = CollectionInfo {
            fields: vec![
                FieldInfo {
                    field: "title".into(),
                    label: "Headline".into(),
                    ..FieldInfo::default()
                },
                FieldInfo {
                    field: "date_updated".into(),
                    ..FieldInfo::default()
                },
            ],
            ..CollectionInfo::default()
        };
        // A field's label (else its key as words) is shown, never the key itself.
        assert_eq!(
            changed(
                &revision(json!({"title": 1, "date_updated": 2}), None),
                Some(&info)
            ),
            "Headline, Date updated"
        );
        assert_eq!(changed(&revision(json!({"views": 2}), None), None), "Views");
        assert_eq!(changed(&revision(json!({}), None), None), "Nothing changed");
        let many = json!({"a": 1, "b": 1, "c": 1, "d": 1, "e": 1, "f": 1});
        assert_eq!(changed(&revision(many, None), None), "A, B, C, … (6)");
    }

    #[test]
    fn a_person_is_named_by_email_and_an_unknown_one_by_words() {
        let users = vec![User {
            id: "u1".into(),
            email: Some("a@b.c".into()),
            ..User::default()
        }];
        assert_eq!(who(&users, &revision(json!({}), Some("u1"))), "a@b.c");
        assert_eq!(
            who(&users, &revision(json!({}), Some("gone"))),
            "Someone you cannot see"
        );
        assert_eq!(who(&users, &revision(json!({}), None)), "Unknown");
        // Issue #1957: a reader who may read nobody is not shown an id.
        let nobody = who(&[], &revision(json!({}), Some("u1")));
        assert_eq!(nobody, "Someone you cannot see");
        // Issue #1356: one of the list whose email and names may not be read is no id either.
        let unread = vec![User {
            id: "u1".into(),
            ..User::default()
        }];
        assert_eq!(
            who(&unread, &revision(json!({}), Some("u1"))),
            "Someone you cannot see"
        );
    }
}
