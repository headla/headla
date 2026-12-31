//! Some fields of one item on a page of another feature (issue #1378): what a project added to its files, in the details of a file. They are
//! drawn, checked and locked as in the item form; the page that shows them saves them together with its own.

use super::area::ItemArea;
use super::problems::{self, Problems};
use super::{actions, changes, live, load, relation_choices, rows, use_editing, use_item, values};
use super::{Editing, Texts};
use crate::api::Refused;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::{ErrorAlert, Loader};
use dioxus::prelude::*;
use headla_core::Key;
use serde_json::{Map, Value};

/// The fields, and what the person typed in them.
#[derive(Clone, PartialEq)]
pub struct Part {
    /// The whole collection: a formula or a rule reads any field of it.
    info: CollectionInfo,
    /// The collection with the shown fields only.
    own: CollectionInfo,
    ed: Editing,
}

/// What a save sends: the changed values, and the form they were read from.
#[derive(Clone, PartialEq, Debug)]
pub struct Sent {
    pub values: Map<String, Value>,
    form: Texts,
}

/// The fields of the item `id` of `collection` whose key `shown` takes.
pub fn use_part(collection: &str, id: Key, shown: impl Fn(&str) -> bool) -> Part {
    let st = use_context::<AppState>();
    let ed = use_editing(Some(id));
    let schema = st.schema.read();
    let info = schema.as_ref().and_then(|s| s.collection(collection));
    let info = info.cloned().unwrap_or_default();
    let own = only(&info, shown);
    Part { info, own, ed }
}

/// The collection with the fields whose key `shown` takes.
fn only(info: &CollectionInfo, shown: impl Fn(&str) -> bool) -> CollectionInfo {
    let mut own = info.clone();
    own.fields.retain(|f| shown(&f.field));
    own
}

/// The changed values as the API takes them, or what is wrong: at the fields, or as a message.
fn values_of(
    own: &CollectionInfo,
    form: &Texts,
    saved: &Texts,
) -> Result<Map<String, Value>, (Problems, Option<String>)> {
    let changed = changes::changed(own, form, saved);
    if changed.is_empty() {
        return Ok(Map::new());
    }
    let found = problems::before_sending(own, form, |f| changed.iter().any(|c| c == f));
    if !found.is_empty() {
        return Err((found, None));
    }
    let mut all = values::payload(own, form, false, &changed)
        .map_err(|e| (Problems::new(), Some(e)))?
        .0;
    all.retain(|key, _| changed.contains(key));
    Ok(all)
}

impl Part {
    /// Is a field changed and not saved?
    pub fn changed(&self) -> bool {
        !changes::changed(&self.own, &self.ed.form.read(), &self.ed.initial.read()).is_empty()
    }

    /// The changed values to save; None when one is wrong, which is then said at its field.
    pub fn sending(&self) -> Option<Sent> {
        let form = self.ed.form.peek().clone();
        let found = values_of(&self.own, &form, &self.ed.initial.peek());
        match found {
            Ok(values) => Some(Sent { values, form }),
            Err((found, message)) => {
                actions::show(&self.own, self.ed, found, message);
                None
            }
        }
    }

    /// Say why the save was refused: at the fields it is about, and in [`Part::error`] what is about none of them.
    pub fn refused(&self, why: &Refused) {
        let (found, message) = problems::from_refused(&self.own, why);
        actions::show(&self.own, self.ed, found, message);
    }

    /// What is wrong and belongs to no field; empty when nothing is.
    pub fn error(&self) -> String {
        (self.ed.error)()
    }

    /// What was `sent` is stored: nothing is wrong any more, and what the server worked out is read. What the person typed while the save ran
    /// was not sent, so it stays in the form as a change (issue #1470).
    pub fn saved(&self, st: AppState, sent: Sent) {
        actions::show(&self.own, self.ed, Problems::new(), None);
        if self.own.fields.is_empty() {
            return;
        }
        let (info, ed) = (self.info.clone(), self.ed);
        let mut initial = ed.initial;
        initial.set(sent.form);
        spawn(async move {
            let _ = load::read_into(st, &info, ed, false).await;
        });
    }
}

/// The fields of `part`, once their values are read; nothing when there are none.
#[component]
pub fn PartFields(part: Part) -> Element {
    if part.own.fields.is_empty() {
        return rsx! {};
    }
    rsx! { Loaded { part } }
}

#[component]
fn Loaded(part: Part) -> Element {
    let st = use_context::<AppState>();
    let load = use_item(st, part.info.clone(), part.ed);
    let found = load.read();
    match &*found {
        None => rsx! { Loader {} },
        Some(Err(why)) => rsx! { ErrorAlert { text: why.message.clone() } },
        Some(Ok(())) => rsx! { Fields { part } },
    }
}

#[component]
fn Fields(part: Part) -> Element {
    let st = use_context::<AppState>();
    let Part { info, own, ed } = part;
    let of = own.clone();
    let choices = use_resource(move || {
        let schema = st.schema.read().clone().unwrap_or_default();
        relation_choices::relation_options(st, of.clone(), schema)
    });
    live::use_sync(info.clone(), ed);
    let read_only = !ed.rights(&st, &info).change;
    let fields = rows::drawn(&info, &own, &live::current(&info, ed), (false, read_only));
    let options = choices.read().clone().unwrap_or_default().options;
    rsx! {
        fieldset { class: "item-card", disabled: read_only, "data-testid": "part-fields",
            ItemArea { fields, rail: true, info, ed, options, changed: vec![], new: false, read_only }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::FieldInfo;
    use crate::presentation::shared::draft::form;
    use serde_json::json;

    fn files() -> CollectionInfo {
        let field = |name: &str, kind: &str, required| FieldInfo {
            required,
            control: "text".into(),
            ..FieldInfo::of_kinds(name, kind, &[])
        };
        CollectionInfo {
            fields: vec![
                field("filename", "string", true),
                field("alt_text", "string", true),
                field("year", "integer", false),
            ],
            ..CollectionInfo::default()
        }
    }

    // The closest tests are those of `values::payload`, which sends every field of the form; this one sends the changed ones of a part.
    #[test]
    fn only_the_changed_fields_of_the_part_are_sent_and_a_wrong_one_is_said_at_its_field() {
        let own = only(&files(), |f| f != "filename");
        let saved = form(&[("alt_text", "A cat"), ("year", "2025")]);
        assert_eq!(values_of(&own, &saved, &saved), Ok(Map::new()));
        let typed = form(&[
            ("alt_text", "A cat"),
            ("year", "2026"),
            ("filename", "b.png"),
        ]);
        let sent = values_of(&own, &typed, &saved).map(Value::Object);
        assert_eq!(sent, Ok(json!({"year": 2026})));
        let wrong = form(&[("alt_text", " "), ("year", "soon")]);
        let (found, message) = values_of(&own, &wrong, &saved).unwrap_err();
        let mut at: Vec<&str> = found.keys().map(String::as_str).collect();
        at.sort_unstable();
        assert_eq!((at, message), (vec!["alt_text", "year"], None));
    }
}
