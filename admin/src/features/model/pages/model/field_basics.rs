//! The top of the add-field sheet (issue #259): what the field is (the kind), what it is called (the label first, the key made from it and
//! editable), how it is stored, then the form of a relation. The label also opens the sheet of a field that is changed.

use super::collection_form::key_of;
use super::field_editor::{edit, FieldDraft};
use super::field_kinds::{choice, kinds};
use super::index_switch::starts_on;
use super::presentation::sample::{default_control, default_format};
use super::relation_form::RelationForm;
use crate::app::state::Schema;
use crate::components::{SelectField, TextField};
use crate::i18n::{key, t, text};
use dioxus::prelude::*;
use headla_core::model::recipes;
use serde_json::Value;

/// The data types of a plain field; the relations come from the recipes of the registry.
const TYPES: [(&str, &str); 8] = [
    ("string", key!("common-short-text")),
    ("text", key!("common-long-text")),
    ("integer", key!("common-integer")),
    ("float", key!("common-decimal")),
    ("boolean", key!("common-boolean")),
    ("dateTime", key!("common-date-time")),
    ("json", "JSON"),
    ("uuid", "UUID"),
];

/// The types to choose from: the plain ones, then a relation for each recipe.
pub fn type_options() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = TYPES
        .iter()
        .map(|(v, l)| (v.to_string(), text(l, &[])))
        .collect();
    out.extend(recipes::shared().all().iter().map(|r| {
        (
            r.id().to_string(),
            t!("model-model-relation", kind = r.meta().label.to_lowercase()),
        )
    }));
    out
}

/// The draft once it is of a data type with its own control and format (the ones the type gives when `choice` has none).
pub fn typed(x: &mut FieldDraft, kind: String) {
    x.index = starts_on(&kind);
    x.kind = kind;
    x.control = String::new();
    x.format = String::new();
    x.control_options = Value::Null;
    x.format_options = Value::Null;
}

/// The id of the choice that stands for a relation.
const RELATION: &str = "relation";

/// The kind the picker shows: the one picked, else the one that matches the data type and control the field has now.
fn shown_kind(d: &FieldDraft, all: &[super::field_kinds::Kind]) -> String {
    if !d.picked.is_empty() {
        return d.picked.clone();
    }
    if recipes::kind(&d.kind).is_some() {
        return RELATION.into();
    }
    let control = if d.control.is_empty() {
        default_control(&d.kind, false).to_string()
    } else {
        d.control.clone()
    };
    all.iter()
        .find(|k| k.field_type.api_name() == d.kind && control.eq(k.control.as_str()))
        .map(|k| k.id.clone())
        .unwrap_or_default()
}

/// Drops the target that a kind with a fixed link (Image, File) gave the draft, so that it is not left behind as a preselected target
/// (a target the person chose is kept).
fn leave_link(x: &mut FieldDraft) {
    if choice(&x.picked).is_some_and(|c| c.links_to.is_some()) {
        x.related = String::new();
    }
}

/// The draft once a data type is chosen under "Stored as".
fn stored_as(x: &mut FieldDraft, kind: String) {
    leave_link(x);
    x.picked = String::new();
    typed(x, kind);
}

/// The draft once the kind `id` is picked: its data type, its control and, for a date or a time, the format that shows only that.
fn pick(x: &mut FieldDraft, id: &str) {
    let Some(c) = choice(id) else {
        return;
    };
    if c.links_to.is_none() {
        leave_link(x);
    }
    x.picked = id.to_string();
    let has = false;
    // A link is the relation `m2o` of the draft (its field is stored as an integer when it is saved), a plain kind its data type.
    let kind = match c.links_to {
        Some(_) => "m2o",
        None => c.field_type.api_name(),
    };
    typed(x, kind.to_string());
    if !default_control(&x.kind, has).eq(c.control.as_str()) {
        x.control = c.control;
    }
    if let Some(target) = c.links_to {
        // Image and File make the link to the media library with the field: the target is not asked for again (issue #1379).
        x.related = target;
    }
    if let Some((format, options)) = c.format {
        if !default_format(&x.kind, has).eq(format.as_str()) {
            x.format = format;
        }
        x.format_options = options;
    }
}

/// The label of the field, first: what the admin calls it.
#[component]
pub fn FieldLabel(
    draft: Signal<Option<FieldDraft>>,
    #[props(default)] derive_key: bool,
) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    rsx! {
        TextField { label: t!("common-label"), value: d.label.clone(), testid: "field-label", max_length: 100,
            placeholder: headla_core::title_case(&d.name.replace('_', " ")),
            description: t!("model-model-what-admin-calls-field-key"),
            oninput: move |v: String| edit(draft, |x| {
                // The key follows the label until it is written by hand.
                if derive_key && (x.name.is_empty() || x.name == key_of(&x.label)) { x.name = key_of(&v); }
                x.label = v;
            }) }
    }
}

/// What a new field is, what it is called and how it is stored (a relation that makes no field of its own has no name), then the form of a relation.
#[component]
pub fn NewFieldBasics(
    draft: Signal<Option<FieldDraft>>,
    schema: Schema,
    collection: String,
) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let recipe = recipes::kind(&d.kind);
    let named_here = recipe.is_none_or(|r| r.adds_field_to_owner() && !r.through_relations());
    let all = kinds();
    let shown = shown_kind(&d, &all);
    let mut options: Vec<(String, String)> = all
        .iter()
        .map(|k| (k.id.clone(), k.label.clone()))
        .collect();
    if let Some(r) = recipe {
        // A relation is not a kind of its own: the sheet says so, instead of an empty choice.
        options.insert(
            0,
            (
                RELATION.into(),
                t!("model-model-relation", kind = r.meta().label.to_lowercase()),
            ),
        );
    }
    let said = all
        .iter()
        .find(|k| k.id == shown)
        .map(|k| k.description.clone())
        .unwrap_or_default();
    rsx! {
        SelectField { label: t!("model-model-what-is-it"), value: shown, options, testid: "field-kind", description: said,
            onchange: move |v: String| edit(draft, |x| pick(x, &v)) }
        if named_here {
            FieldLabel { draft, derive_key: true }
            TextField { label: t!("common-name"), value: d.name.clone(), required: true, placeholder: t!("model-model-field-key-example"), testid: "field-name",
                description: t!("model-model-field-key-help"), oninput: move |v| edit(draft, |x| x.name = v) }
        }
        SelectField { label: t!("model-model-stored-as"), value: d.kind.clone(), options: type_options(), testid: "field-type",
            onchange: move |v: String| edit(draft, |x| stored_as(x, v)) }
        if recipe.is_some() {
            RelationForm { draft, schema, collection }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `field_kinds::tests::image_and_file_are_kinds_...` (the kinds); this one needs the draft, which only this module changes.
    #[test]
    fn picking_image_makes_a_link_to_files_with_the_image_control_and_a_plain_kind_leaves_no_target(
    ) {
        let mut d = FieldDraft::default();
        pick(&mut d, "c:image");
        assert_eq!(
            (d.kind.as_str(), d.control.as_str(), d.related.as_str()),
            ("m2o", "image", "files")
        );
        let mut d = FieldDraft::default();
        pick(&mut d, "c:file");
        assert_eq!((d.control.as_str(), d.related.as_str()), ("file", "files"));
        // Image and then Tags on the same draft: the target of the first must not stay (and not come back under a relation type).
        let mut d = FieldDraft::default();
        pick(&mut d, "c:image");
        pick(&mut d, "c:tags");
        assert!(d.related.is_empty());
        let mut d = FieldDraft::default();
        pick(&mut d, "c:image");
        stored_as(&mut d, "m2o".into());
        assert!(d.related.is_empty());
        // A target the person chose is theirs: a plain kind picked after it leaves it alone.
        let mut d = FieldDraft {
            related: "authors".into(),
            ..FieldDraft::default()
        };
        pick(&mut d, "c:tags");
        assert_eq!(d.related, "authors");
    }
}
