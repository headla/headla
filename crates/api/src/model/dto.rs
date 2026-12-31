//! Schema DTOs: collections, fields and relations as the API sends and
//! receives them (separate from the core models).

use super::body_aliases;
pub use super::index_dto::{index_fields, index_wire};
use super::layout_dto::layout_from_meta;
pub use super::order_dto::{collection_order, field_order, sql_preview, Preview};
pub use super::relation_dto::{conversion_request, relation_json, relation_request};
use super::rules_dto::{rules_json, text_or_null};
use headla_core::i18n::builtin;
use headla_core::items::{shape_refusal, told};
use headla_core::model::relation_only;
use headla_core::model::system::{is_system, must_be_renamed};
use headla_core::presentation::{controls, formats};
use headla_core::*;
use headla_services::{CollectionPatch, FieldPatch, NewCollection, SeenCollection, SeenField};
use headla_wire::{model as wire, model_field as shapes};
use serde_json::Value;

/// One choice: the text shown is its value in words.
fn choice_wire(value: &str) -> wire::Choice {
    let (text, value) = (title_case(value), value.to_string());
    wire::Choice { text, value }
}

/// The field as `/fields` returns it, with what the caller may do with it; only a field of the caller's `model_view` is answered.
pub fn field_wire(coll: &str, seen: SeenField<'_>) -> wire::Field {
    let (f, rights) = (seen.field(), seen.rights());
    let mut kinds: Vec<String> = vec![];
    if f.field_type.is_relation() {
        kinds.push(f.field_type.spec().id().to_string());
    }
    if let Some(s) = &f.kind {
        kinds.push(s.clone());
    }
    let choices: Vec<_> = f.choices.iter().map(|c| choice_wire(c)).collect();
    wire::Field {
        collection: coll.to_string(),
        field: f.field.clone(),
        field_type: f.field_type.api_name().to_string(),
        meta: wire::FieldMeta {
            required: f.required,
            readonly: f.readonly,
            hidden: f.hidden,
            searchable: f.searchable,
            full_text: f.full_text,
            help_text: f.help_text.clone(),
            label: f.label.clone(),
            place: f.effective_place().api_name().to_string(),
            width: f.width.map(|w| w.api_name().to_string()),
            section: f.section.clone(),
            collapsible: f.collapsible,
            kind: (!kinds.is_empty()).then_some(kinds),
            options: (!choices.is_empty()).then_some(wire::Choices { choices }),
            // How the value is edited (the control) and shown in tables (the format): the ones that
            // are set, else the ones the type gives, with every option filled in.
            control: f.effective_control().id().to_string(),
            control_options: f.control_options_full(),
            format: f.effective_format().id().to_string(),
            format_options: f.format_options_full(),
            formula: f.formula.clone(),
            rules: f.rules.iter().map(super::rules_dto::rule_wire).collect(),
        },
        schema: wire::FieldSchema {
            name: f.field.clone(),
            is_primary_key: f.is_pk(),
            has_auto_increment: f.is_pk(),
            is_nullable: !f.required && !f.is_pk(),
            is_unique: f.unique || f.is_pk(),
            is_indexed: f.index,
            default_value: f.default_value.clone(),
            foreign_key_table: f.related_collection.clone(),
            foreign_key_column: relation_only::shown(f, "foreign_key_column"),
            // What happens to the link when the target is deleted.
            on_delete: relation_only::shown(f, "on_delete"),
            // Where a field with no column reads from: a one-to-many (the field of the other collection that points
            // back), a many-to-many (the junction collection and its two fields).
            related_field: f.related_field.clone(),
            junction_collection: f.junction_collection.clone(),
            junction_field: f.junction_field.clone(),
            related_key: link_key(f),
        },
        can_read: rights.read,
        can_create: rights.create,
        can_update: rights.update,
    }
}

/// The kind of key a link holds, as the server reads and checks it (issue #1028): the kind of the collection it points at, a number
/// for a relation to a collection the server does not know (as `coerce_key` reads it); none for a field that is no link.
fn link_key(f: &Field) -> Option<String> {
    f.related_key
        .or_else(|| f.field_type.is_relation().then(Default::default))
        .map(|k| k.id().to_string())
}

/// The field as `/fields` returns it, as JSON, with the help Headla wrote itself in the reader's language `lang` (issue #239;
/// the export keeps the saved words).
pub fn field_json(coll: &str, f: SeenField<'_>, lang: &str) -> Value {
    serde_json::to_value(field_wire_in(coll, f, lang)).unwrap_or(Value::Null)
}

/// The wire shape of a field with the help Headla wrote itself in the reader's language `lang` (issue #239).
pub fn field_wire_in(coll: &str, f: SeenField<'_>, lang: &str) -> wire::Field {
    let mut wire = field_wire(coll, f);
    wire.meta.help_text = builtin::field_help(lang, f.help_key(), &wire.meta.help_text);
    wire
}

/// A body read as the shape `T` of `headla-wire`: what is wrong with it is a 400 that says which member.
fn typed<T: serde::de::DeserializeOwned>(body: Value) -> ApiResult<T> {
    serde_json::from_value(body).map_err(|e| ApiError::invalid_payload(shape_refusal(&e)))
}

/// The control or format `named` names; None when it is left out or null.
fn named<T>(
    key: &str,
    named: &Option<Option<String>>,
    from_name: impl Fn(&str) -> Option<T>,
) -> ApiResult<Option<T>> {
    let no = |s: &str| ApiError::field(key, format!("There is no {key} \"{}\".", told(s)));
    match named.as_ref().and_then(Option::as_deref) {
        None => Ok(None),
        Some(s) => from_name(s).map(Some).ok_or_else(|| no(s)),
    }
}

/// Build a field from an API payload (`POST /fields/:collection`): a [`shapes::FieldBody`], and the relation-only properties of
/// the body as it came (a plain field that names one is refused).
pub fn field_from_json(v: &Value) -> ApiResult<Field> {
    field_from_body(typed(body_aliases::new_field(v))?, v)
}

fn field_from_body(body: shapes::FieldBody, raw: &Value) -> ApiResult<Field> {
    let (meta, schema) = (body.meta.set, body.schema.unwrap_or_default());
    let kinds = body.meta.kind.unwrap_or_default();
    let layout = layout_from_meta(&meta);
    // The collection a relation points at, under either name, in `schema` or at the top (issue #620).
    let given = relation_only::given(raw);
    let related = relation_only::target(&given);
    let type_name = body.field_type.as_deref().unwrap_or("string");
    let unknown = || format!("Unknown field type \"{}\".", told(type_name));
    let mut kind =
        FieldType::from_api(type_name).ok_or_else(|| ApiError::invalid_payload(unknown()))?;
    let relation = FieldType::from_api("m2o").filter(|_| kinds.iter().any(|s| s == "m2o"));
    if let Some(r) = relation.or_else(|| kind.as_relation().filter(|_| related.is_some())) {
        kind = r;
    }
    let mut f = Field::new(&body.field, kind);
    // A relation names its collection and a uuid may name the users (issue #393); the name is kept for every type, so anything
    // else a field names is refused when the field is checked (issue #516), never dropped. Any other relation-only property the
    // field would drop is refused here: on a plain field (issue #519) and on a new relation (issue #620).
    f.related_collection = related;
    relation_only::refuse_on_new(&given, &f)?;
    f.kind = kinds.into_iter().find(|s| AUTO_KINDS.contains(&s.as_str()));
    f.required = meta.required.unwrap_or(false);
    f.readonly = meta.readonly.unwrap_or(f.kind.is_some());
    f.set_hidden(meta.hidden.unwrap_or(false));
    f.searchable = meta.searchable.unwrap_or(f.searchable);
    f.full_text = meta.full_text.unwrap_or(false);
    // As it was sent: help Headla writes, sent back translated, becomes its English source where the collection is known (#239).
    f.help_text = meta.help_text.unwrap_or_default();
    f.unique = schema.is_unique;
    f.index = schema.is_indexed;
    f.default_value = schema.default_value;
    if let Some(c) = meta.options {
        f.choices = c.choices;
    }
    f.place = named("place", &meta.place, headla_core::Place::from_api)?;
    headla_services::apply_layout(&mut f, &layout)?;
    f.control = named("control", &meta.control, |id| {
        controls::shared().get(id).map(|c| c.id().to_string())
    })?;
    f.format = named("format", &meta.format, |id| {
        formats::shared().get(id).map(|f| f.id().to_string())
    })?;
    f.control_options = meta.control_options.unwrap_or(Value::Null);
    f.format_options = meta.format_options.unwrap_or(Value::Null);
    f.formula = headla_core::items::rules::formula_from(&text_or_null(meta.formula))?;
    f.rules = headla_core::items::rules::rules_from(&rules_json(meta.rules))?;
    Ok(f)
}

/// The collection as `/collections` returns it; only a collection of the caller's `model_view` is answered.
pub fn collection_wire(c: &SeenCollection) -> wire::Collection {
    wire::Collection {
        collection: c.collection.clone(),
        // The project may have made a collection of a reserved name before it was reserved: that one is not Headla's (issue #1470).
        system: is_system(&c.collection) && !must_be_renamed(&c.collection),
        meta: wire::CollectionMeta {
            collection: c.collection.clone(),
            icon: c.icon.clone(),
            color: c.color.clone(),
            description: c.description.clone(),
            is_single: c.is_single,
            id_type: c.id_type.clone(),
            title_field: c.title_field.clone(),
            label: c.label.clone(),
            group: c.group.clone(),
            sort: i64::from(c.sort),
            singular: c.singular.clone(),
            plural: c.plural.clone(),
            search_language: c.language().to_string(),
            hidden: false,
        },
        schema: wire::Table {
            name: c.collection.clone(),
        },
        indexes: c.indexes.iter().map(index_wire).collect(),
    }
}

/// The collection as `/collections` returns it, as JSON.
pub fn collection_json(c: &SeenCollection) -> Value {
    serde_json::to_value(collection_wire(c)).unwrap_or(Value::Null)
}

/// `POST /collections`: a [`headla_wire::model_change::NewCollection`].
pub fn new_collection(b: &Value) -> ApiResult<NewCollection> {
    let body: headla_wire::model_change::NewCollection = typed(body_aliases::new_collection(b))?;
    let raw = b.get("fields").and_then(Value::as_array);
    let raw_of = |at: usize| raw.and_then(|l| l.get(at)).unwrap_or(&Value::Null);
    let fields = body
        .fields
        .into_iter()
        .enumerate()
        .map(|(at, f)| field_from_body(f, raw_of(at)))
        .collect::<ApiResult<Vec<_>>>()?;
    let meta = body.meta;
    Ok(NewCollection {
        name: body.collection,
        is_single: meta.is_single,
        icon: meta.icon,
        color: meta.color,
        description: meta.description,
        id_type: meta.id_type,
        search_language: meta.search_language,
        fields,
    })
}

/// `PATCH /collections/:c`: a [`headla_wire::model_change::CollectionChange`] (its members may also be the body itself).
pub fn collection_patch(patch: &Value) -> ApiResult<CollectionPatch> {
    body_aliases::parts_are_objects(patch, &["meta"])?;
    let change: headla_wire::model_change::CollectionChange =
        typed(body_aliases::collection_change(patch))?;
    let m = change.meta;
    Ok(CollectionPatch {
        icon: m.icon,
        color: m.color,
        description: m.description,
        is_single: m.is_single,
        title_field: m.title_field,
        label: m.label,
        group: m.group,
        sort: m.sort,
        singular: m.singular,
        plural: m.plural,
        id_type: m.id_type,
        search_language: m.search_language,
    })
}

/// A control, format or place that a change names: `null` resets it to the type's own.
pub(super) fn reset_or(named: Option<Option<String>>) -> Option<Value> {
    named.map(|n| n.map_or(Value::Null, Value::String))
}

/// `PATCH /fields/:c/:f`: a [`shapes::FieldChange`] (its members may also stand at the top of the body).
pub fn field_patch(patch: &Value) -> ApiResult<FieldPatch> {
    body_aliases::parts_are_objects(patch, &["meta", "schema"])?;
    let change: shapes::FieldChange = typed(body_aliases::field_change(patch))?;
    let (m, schema) = (change.meta, change.schema.unwrap_or_default());
    Ok(FieldPatch {
        required: m.required,
        readonly: m.readonly,
        hidden: m.hidden,
        searchable: m.searchable,
        full_text: m.full_text,
        help_text: m.help_text,
        choices: m.options.map(|o| Value::from(o.choices)),
        default_value: schema.default_value.map(|v| v.unwrap_or(Value::Null)),
        unique: schema.is_unique,
        index: schema.is_indexed,
        control: reset_or(m.control),
        control_options: m.control_options,
        format: reset_or(m.format),
        format_options: m.format_options,
        label: m.label,
        place: reset_or(m.place),
        width: reset_or(m.width),
        section: reset_or(m.section),
        collapsible: m.collapsible,
        formula: m.formula.map(|f| text_or_null(Some(f))),
        rules: m.rules.map(|r| rules_json(Some(r))),
        relation_properties: relation_only::given(patch),
    })
}
