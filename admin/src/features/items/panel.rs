//! The right panel on an item page: this item's details (id, dates, who made
//! it), its history and translations.

use crate::app::shell::aside::panels::SelectedRow;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, Rights};
use crate::components::Loader;
use crate::features::items::api as items_api;
use crate::features::items::history::{use_return_focus, History};
use crate::features::items::pages::item::to_text;
use crate::features::items::versions::{Schedules, Versions};
use crate::features::users::{api as users_api, called};
use crate::i18n::t;
use crate::i18n::{dates, env, isolate};
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::items::Item;
use headla_wire::users::User;
use serde_json::Value;

/// One automatic field of the item as the panel says it: times in the
/// reader's format, people by email. `users` is None while the people are read: a person has no text then, as an empty list
/// says that the reader may read nobody (issue #1957).
fn field_text(f: &FieldInfo, v: &Value, users: Option<&[User]>) -> Option<String> {
    let by_user = f.kinds.iter().any(|k| k.starts_with("user-"));
    Some(match v {
        Value::String(s) if by_user => return users.map(|all| called(all, s)),
        Value::String(s) => {
            dates::time(s, &env()).map_or_else(|| to_text(f, v), |when| isolate(&when))
        }
        other => to_text(f, other),
    })
}

/// What the panel writes beside an automatic field: its text, "set on save" for one without a value, and nothing for a person
/// whose name is still read.
fn shown(f: &FieldInfo, item: Option<&Item>, users: Option<&[User]>) -> String {
    let text = item.map(|i| field_text(f, &i[f.field.as_str()], users));
    match text.unwrap_or_else(|| Some(String::new())) {
        None => String::new(),
        Some(text) if text.is_empty() => t!("items-panel-set-on-save"),
        Some(text) => text,
    }
}

#[component]
fn Details(
    info: CollectionInfo,
    item: Option<Item>,
    #[props(!optional)] users: Option<Vec<User>>,
) -> Element {
    rsx! {
        section { class: "aside-section", "data-testid": "aside-details",
            h3 { class: "aside-heading", {t!("common-details")} }
            dl { class: "kv aside-kv",
                dt { {t!("common-collection")} }
                // The collection's label ("Authors"), never its key (issue #545 review).
                dd { "data-testid": "aside-collection", {info.title()} }
                for f in info.fields.iter().filter(|f| f.automatic()) {
                    dt { key: "{f.field}-k", "{f.title()}" }
                    dd { {shown(f, item.as_ref(), users.as_deref())} }
                }
            }
        }
    }
}

#[component]
fn Translations() -> Element {
    rsx! {
        section { class: "aside-section", "data-testid": "aside-translations",
            h3 { class: "aside-heading", {t!("items-panel-translations")} }
            p { class: "dimmed small", {t!("items-panel-no-languages-are-set-up")} }
        }
    }
}

/// `id` is the item being edited; `single` says the collection holds one item
/// (found without an id). Neither: a new item.
#[component]
pub fn ItemAside(collection: String, id: Option<Key>, #[props(default)] single: bool) -> Element {
    let st = use_context::<AppState>();
    // Each section asks only for what the person may read, so nothing is asked before that is known (issue #1554).
    if st.abilities.read().is_none() {
        return rsx! { Loader {} };
    }
    rsx! { Sections { collection, id, single } }
}

/// The sections of the panel, drawn once it is known what the person may do.
#[component]
fn Sections(collection: String, id: Option<Key>, single: bool) -> Element {
    let st = use_context::<AppState>();
    let info = st
        .schema
        .read()
        .as_ref()
        .and_then(|s| s.collection(&collection).cloned());
    let back = use_return_focus();
    // The rights on the item, with the version of the data they were read at: a save can close the item (issue #1554).
    let mut read = use_signal(|| None);
    let name = collection.clone();
    let item = use_resource(move || {
        let name = name.clone();
        async move {
            let version = (st.version)();
            if id.is_none() && !single {
                return None;
            }
            let (item, rights) = items_api::one_for_form(st, &name, id, &[]).await.ok()?;
            read.set(Some((version, rights)));
            Some((item, rights))
        }
    });
    let users = use_resource(move || users_api::to_name(st));
    let Some(info) = info else {
        return rsx! {};
    };
    let (loaded, rights) = item.read().clone().flatten().unzip();
    let may_change = rights.is_some_and(|r| Rights::of(&st, &collection).on_item(r).change);
    let known = id.or_else(|| loaded.as_ref().and_then(super::pages::key_of));
    let people = users.read().clone();
    // An entry picked in the history is shown in place of the details, above the history that stays to pick another from (issue #512).
    let picked = st.active.read().is_some();
    rsx! {
        div { class: "stack", "data-testid": "aside-item",
            if picked { SelectedRow {} } else { Details { info, item: loaded, users: people } }
            if let Some(i) = known {
                History { collection: collection.clone(), id: i, back }
                // The server shows versions and scheduled changes only to a person who may change the item (`reading` in the revisions
                // service), so nobody else asks for them: a refused request is a failed authorization in the security log (issue #1554).
                if !picked && may_change {
                    Versions { collection: collection.clone(), id: i, rights: read }
                    Schedules { collection: collection.clone(), id: i, rights: read }
                }
            } else {
                section { class: "aside-section",
                    h3 { class: "aside-heading", {t!("items-panel-history")} }
                    p { class: "dimmed small", {t!("items-panel-history-starts-when-item-is")} }
                }
            }
            if !picked { Translations {} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, kind: &str, kinds: &[&str]) -> FieldInfo {
        FieldInfo::of_kinds(name, kind, kinds)
    }

    #[test]
    fn automatic_fields_read_as_times_and_people() {
        let users = vec![User {
            id: "u1".into(),
            email: Some("a@b.c".into()),
            ..User::default()
        }];
        let created = field("date_created", "dateTime", &["date-created"]);
        let field_text = |f: &FieldInfo, v: &Value, users: &[User]| {
            field_text(f, v, Some(users)).expect("the people are read")
        };
        let text = field_text(&created, &json!("2026-11-25T09:17:59.5+00:00"), &users);
        assert_eq!(text, "25 Nov 2026 at 09:17 UTC");
        let by = field("user_created", "uuid", &["user-created"]);
        assert_eq!(field_text(&by, &json!("u1"), &users), "a@b.c");
        assert_eq!(
            field_text(&by, &json!("gone"), &users),
            "Someone you cannot see",
            "an unknown person is no id (issue #1936)"
        );
        // Issue #1356: one of the list whose email and names may not be read is no id either.
        let unread = vec![User {
            id: "u1".into(),
            ..User::default()
        }];
        assert_eq!(
            field_text(&by, &json!("u1"), &unread),
            "Someone you cannot see"
        );
        let id = FieldInfo {
            primary: true,
            ..field("id", "integer", &[])
        };
        assert_eq!(field_text(&id, &json!(7), &users), "7");
        assert_eq!(field_text(&created, &Value::Null, &users), "");
    }

    // The closest test is the one above; it says how a value reads once the people are known, and this what the panel says before that.
    #[test]
    fn a_person_is_not_named_before_the_people_are_read() {
        let by = field("user_created", "uuid", &["user-created"]);
        let created = field("date_created", "dateTime", &["date-created"]);
        let item: Item = serde_json::from_value(json!({
            "user_created": "u1",
            "date_created": "2026-11-25T09:17:59.5+00:00",
        }))
        .expect("an item");
        let unsaved: Item = serde_json::from_value(json!({"user_created": null})).expect("an item");
        // Issue #1957: "not read yet" names nobody, and an empty list is that of a reader who may read nobody.
        assert_eq!(field_text(&by, &json!("u1"), None), None);
        assert_eq!(shown(&by, Some(&item), None), "");
        assert_eq!(shown(&by, Some(&item), Some(&[])), "Someone you cannot see");
        // What names no person does not wait for the people.
        let at = "25 Nov 2026 at 09:17 UTC";
        assert_eq!(shown(&created, Some(&item), None), at);
        assert_eq!(shown(&by, Some(&unsaved), None), "set on save");
        assert_eq!(shown(&by, None, None), "set on save");
    }
}
