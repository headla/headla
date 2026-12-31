//! The `linked-item` control (admin half): the one item of another collection that a one-to-one links to. It shows the linked
//! item and lets a person choose another (the shared select with its search box), make a new one in a dialog (saved with
//! this item, in one request), open it, or unlink it. A file is only chosen: an upload makes it (issue #1699). The form keeps the key of the chosen item as text, or, for an item
//! that is not saved yet, the JSON object that will be sent.

use crate::i18n::{isolate, t};
use crate::app::state::{built_in_title, AppState, FieldInfo};
use crate::components::{ErrorAlert, Modal};
use crate::presentation::controls::relation::RelationControl;
use crate::presentation::controls::FieldControl;
use crate::presentation::shared::draft::{draft_json, draft_label, fillable};
use crate::presentation::shared::{labeled, Ctl, Offered};
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;
use serde_json::Value;
use std::collections::HashMap;

/// What the form holds for the field.
#[derive(Debug, PartialEq)]
enum Linked {
    Nothing,
    Key(headla_core::Key),
    New(Value),
}

/// The form text read as what it stands for: a key of the kind of the linked collection's keys (issue #977), or an item to make.
fn read(f: &FieldInfo, text: &str) -> Linked {
    let t = text.trim();
    if t.starts_with('{') {
        return serde_json::from_str(t).map_or(Linked::Nothing, Linked::New);
    }
    f.link_key(t).map_or(Linked::Nothing, Linked::Key)
}

/// Can the form make a new item of `related`? Not a file: only an upload brings its bytes, so the API refuses one made here (issue #1699).
fn makes_new(related: &str) -> bool {
    related != headla_core::files::COLLECTION
}

/// The values of a draft as the text of a form, to edit it again.
fn texts_of(draft: &Value) -> HashMap<String, String> {
    draft
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            (k.clone(), text)
        })
        .collect()
}

/// The dialog that makes a new item of `related`: its fields, and Add when they are right.
#[component]
fn MakeItem(
    related: String,
    first: Value,
    testid: String,
    on_close: EventHandler<()>,
    on_add: EventHandler<Value>,
) -> Element {
    let st = use_context::<AppState>();
    let info = st
        .schema
        .read()
        .as_ref()
        .and_then(|s| s.collection(&related).cloned())
        .unwrap_or_default();
    let mut form = use_signal(move || texts_of(&first));
    let mut error = use_signal(String::new);
    let fields = info.fields.clone();
    // The name a person gave the collection, else its built-in name in the language of the admin (issue #995).
    let named = if info.name.is_empty() { built_in_title(&related) } else { info.title() };
    let title = t!("controls-linked-item-new-item-in", related = isolate(&named));
    rsx! {
        Modal { title, on_close: move |_| on_close.call(()), testid: "linked-item-modal",
            if !error().is_empty() { ErrorAlert { text: error() } }
            div { class: "grid-2",
                for f in fillable(&info.fields).into_iter().cloned() {
                    {
                        let name = f.field.clone();
                        let value = form.read().get(&f.field).cloned().unwrap_or_default();
                        rsx! {
                            FieldControl { key: "{f.field}", f, value, onchange: move |v: String| { form.write().insert(name.clone(), v); } }
                        }
                    }
                }
            }
            div { class: "modal-foot",
                button { class: "btn btn-default", r#type: "button", onclick: move |_| on_close.call(()), {t!("common-cancel")} }
                button {
                    class: "btn btn-filled", r#type: "button", "data-testid": "{testid}-create-save",
                    onclick: move |_| match draft_json(&fields, &form.read()) {
                        Ok(v) => on_add.call(v),
                        Err(e) => error.set(e),
                    },
                    {t!("controls-linked-item-add")}
                }
            }
        }
    }
}

/// The linked item, with choose, create, open and unlink.
#[component]
pub fn LinkedItemControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    options: Offered,
) -> Element {
    let st = use_context::<AppState>();
    let mut making = use_signal(|| false);
    let related = f.related.clone().unwrap_or_default();
    let linked = read(&f, &value);
    let new_value = match &linked {
        Linked::New(v) => v.clone(),
        _ => Value::Null,
    };
    rsx! {
        div { class: "linked-item", "data-testid": "{testid}-linked",
            match &linked {
                Linked::New(draft) => rsx! {
                    div { class: "linked-draft", "data-testid": "{testid}-draft",
                        span { class: "badge blue", {t!("controls-linked-item-new")} }
                        span { "{draft_label(draft)}" }
                        span { class: "dimmed small", {t!("controls-linked-item-saved-together-with-this-item")} }
                    }
                },
                _ => rsx! {
                    RelationControl { f: f.clone(), value: value.clone(), onchange, testid: testid.clone(), disabled, options: options.clone() }
                },
            }
            if !disabled {
                div { class: "linked-actions",
                    match &linked {
                        Linked::Key(id) => rsx! {
                            button {
                                class: "btn btn-default btn-sm", r#type: "button", "data-testid": "{testid}-open",
                                onclick: { let (related, id) = (related.clone(), *id); move |_| st.open_item(&related, id) },
                                {t!("common-open")}
                            }
                        },
                        _ => rsx! {},
                    }
                    if makes_new(&related) {
                        button {
                            class: "btn btn-default btn-sm", r#type: "button", "data-testid": "{testid}-create",
                            onclick: move |_| making.set(true),
                            if matches!(linked, Linked::New(_)) { {t!("controls-linked-item-edit-new-item")} } else { {t!("controls-linked-item-create-new")} }
                        }
                    }
                    if linked != Linked::Nothing && !f.required {
                        button {
                            class: "btn btn-subtle btn-sm", r#type: "button", "data-testid": "{testid}-unlink",
                            "aria-label": t!("controls-linked-item-unlink", field = isolate(&f.field)),
                            onclick: move |_| onchange.call(String::new()),
                            {t!("controls-linked-item-unlink-2")}
                        }
                    }
                }
            }
            if making() {
                MakeItem {
                    related: related.clone(), first: new_value, testid: testid.clone(),
                    on_close: move |_| making.set(false),
                    on_add: move |v: Value| { onchange.call(v.to_string()); making.set(false); },
                }
            }
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `linked-item` control.
    LinkedItem: "linked-item"
}

impl ControlView for LinkedItem {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, options, disabled, testid, .. } = c.clone();
        labeled(c, rsx! { LinkedItemControl { f, value, onchange, testid, disabled, options } })
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("linked-item", "o2o", serde_json::json!(2)).items(&[
            ("", &t!("common-none-option")),
            ("1", &t!("controls-linked-item-ada-1")),
            ("2", &t!("controls-linked-item-bo-2")),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_form_text_is_nothing_a_key_or_an_item_that_is_not_saved_yet() {
        let any = FieldInfo::default();
        assert_eq!(read(&any, ""), Linked::Nothing);
        assert_eq!(read(&any, " 7 "), Linked::Key(7.into()));
        let uuid = "0190c0de-0000-7000-8000-000000000042";
        assert_eq!(read(&any, uuid), Linked::Key(headla_core::Key::read(uuid).unwrap_or(7.into())));
        assert_eq!(read(&any, "x y"), Linked::Nothing);
        // A one-to-one link to an item of a text collection (issue #509).
        let hall = headla_core::Key::read("hall-a").unwrap_or(7.into());
        assert_eq!(read(&any, "hall-a"), Linked::Key(hall));
        assert_eq!(read(&any, "{\"bio\":\"hi\"}"), Linked::New(json!({"bio": "hi"})));
        assert_eq!(read(&any, "{broken"), Linked::Nothing);
        // A link whose collection's kind of key is known holds only a key of that kind (issue #977).
        use headla_core::model::id_types::KeyKind;
        let to = |key: KeyKind| FieldInfo { related_key: Some(key), ..FieldInfo::default() };
        let acme = headla_core::Key::read("acme").unwrap_or(7.into());
        assert_eq!(read(&to(headla_core::model::key_kinds::text::kind()), "acme"), Linked::Key(acme));
        assert_eq!(read(&to(headla_core::model::key_kinds::text::kind()), "a b"), Linked::Nothing);
        assert_eq!(read(&to(headla_core::model::key_kinds::text::kind()), "7"), Linked::Nothing);
        assert_eq!(read(&to(headla_core::model::key_kinds::number::kind()), "acme"), Linked::Nothing);
        assert_eq!(read(&to(headla_core::model::key_kinds::number::kind()), "7"), Linked::Key(7.into()));
    }

    #[test]
    fn a_draft_is_edited_again_from_its_values_as_text() {
        let texts = texts_of(&json!({"bio": "hi", "age": 3, "gone": null}));
        assert_eq!(texts["bio"], "hi");
        assert_eq!(texts["age"], "3");
        assert_eq!(texts["gone"], "");
    }
}
