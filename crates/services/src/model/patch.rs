//! Changes to collections and fields: which options a patch may set (pure).

pub use super::look::{check_color, check_icon};
use headla_core::items::told;
use headla_core::model::index::check_flag;
use headla_core::model::{id_types, relation_only};
use headla_core::presentation::{controls, formats};
use headla_core::search::{language, words};
use headla_core::*;
use serde_json::Value;

/// A change to a collection's options; None leaves a value as it is.
#[derive(Default, Debug, Clone)]
pub struct CollectionPatch {
    /// A Lucide icon name ("file-text"); empty = the default icon.
    pub icon: Option<String>,
    /// `#rrggbb`; empty = the default colour.
    pub color: Option<String>,
    pub description: Option<String>,
    pub is_single: Option<bool>,
    /// Some(None) clears the title field.
    pub title_field: Option<Option<String>>,
    /// What the admin calls the collection; empty = its key written as words.
    pub label: Option<String>,
    /// The folder of the sidebar the collection is in (issue #280); empty = none.
    pub group: Option<String>,
    /// Where it stands in the sidebar: lower first.
    pub sort: Option<i64>,
    /// What one item is called (issue #316); empty = "item".
    pub singular: Option<String>,
    /// What several items are called; empty = "items".
    pub plural: Option<String>,
    /// The ID type of the items made from now on (issue #286): `uuid4` and `uuid7` switch, keys that exist stay.
    pub id_type: Option<String>,
    /// The search language of its long texts (issue #293); empty is `simple`.
    pub search_language: Option<String>,
}

/// A change to a field's options (its type and name stay); None leaves a value.
#[derive(Default, Debug, Clone)]
pub struct FieldPatch {
    pub required: Option<bool>,
    pub readonly: Option<bool>,
    pub hidden: Option<bool>,
    pub searchable: Option<bool>,
    /// Found by its words too, through a full-text index (issue #293); only a long text.
    pub full_text: Option<bool>,
    pub help_text: Option<String>,
    pub choices: Option<Value>,
    pub default_value: Option<Value>,
    pub unique: Option<bool>,
    /// An index on this field alone (issue #222).
    pub index: Option<bool>,
    /// A control name; JSON null (`Some(Value::Null)`) goes back to the control the type gives.
    pub control: Option<Value>,
    pub control_options: Option<Value>,
    /// A format name; JSON null goes back to the format the type gives.
    pub format: Option<Value>,
    pub format_options: Option<Value>,
    /// What the admin calls the field; empty = its key written as words.
    pub label: Option<String>,
    /// `main` or `details`; JSON null goes back to the place of the control (issue #495).
    pub place: Option<Value>,
    /// `full` or `half`; JSON null goes back to the width its control needs (issue #284).
    pub width: Option<Value>,
    /// The heading of a section of the item form; JSON null or empty text takes it away (issue #284).
    pub section: Option<Value>,
    /// Does the section fold? Only under a heading.
    pub collapsible: Option<bool>,
    /// The formula and the form rules (issue #95): text or a list; JSON null removes them.
    pub formula: Option<Value>,
    pub rules: Option<Value>,
    /// The relation-only properties the change sends (issue #519): a change never sets one, so a value other than the one the
    /// field has is refused.
    pub relation_properties: Vec<(&'static str, Value)>,
}

/// A folder name: text of at most 60 characters, with no control characters; empty is no folder.
pub fn check_group(group: &str) -> ApiResult<Option<String>> {
    let group = group.trim();
    if group.chars().count() > MAX_FOLDER_LEN || group.chars().any(char::is_control) {
        return Err(ApiError::field(
            "group",
            format!("A folder name is text of at most {MAX_FOLDER_LEN} characters."),
        ));
    }
    Ok(Some(group.to_string()).filter(|g| !g.is_empty()))
}

/// What one item, or several, are called: text of at most 40 characters, with no control characters; empty is none.
pub fn check_name(field: &str, name: &str) -> ApiResult<Option<String>> {
    let name = name.trim();
    if name.chars().count() > MAX_NOUN_LEN || name.chars().any(char::is_control) {
        return Err(ApiError::field(
            field,
            format!("A name is text of at most {MAX_NOUN_LEN} characters."),
        ));
    }
    Ok(Some(name.to_string()).filter(|n| !n.is_empty()))
}

/// The place in the sidebar: a whole number from 0 to 10000.
pub fn check_sort(sort: i64) -> ApiResult<i32> {
    i32::try_from(sort)
        .ok()
        .filter(|n| (0..=10_000).contains(n))
        .ok_or_else(|| ApiError::field("sort", "The order is a whole number from 0 to 10000."))
}

/// A label: text of at most 100 characters, with no control characters; empty clears it.
pub fn check_label(label: &str) -> ApiResult<Option<String>> {
    let label = label.trim();
    if label.chars().count() > MAX_LABEL_LEN || label.chars().any(char::is_control) {
        return Err(ApiError::field(
            "label",
            format!("A label is text of at most {MAX_LABEL_LEN} characters."),
        ));
    }
    Ok(Some(label.to_string()).filter(|l| !l.is_empty()))
}

/// The place of a field in the item form: `main` or `details`, or null for the place of its control (issue #495).
pub fn check_place(place: &Value) -> ApiResult<Option<Place>> {
    let bad = || ApiError::field("place", "A place is \"main\" or \"details\".");
    match place {
        Value::Null => Ok(None),
        Value::String(name) => Place::from_api(name).map(Some).ok_or_else(bad),
        _ => Err(bad()),
    }
}

/// The collection after the patch; the title field must exist.
pub fn apply_collection(c: &Collection, p: &CollectionPatch) -> ApiResult<Collection> {
    let mut out = c.clone();
    if let Some(t) = &p.title_field {
        let t = t
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(f) = t.as_deref().filter(|f| c.field(f).is_none()) {
            return Err(ApiError::invalid_payload(format!(
                "Field \"{f}\" doesn't exist in \"{}\".",
                c.collection,
                f = told(f)
            )));
        }
        out.title_field = t;
    }
    if let Some(s) = &p.icon {
        check_icon(s)?;
        out.icon = s.clone();
    }
    if let Some(s) = &p.color {
        check_color(s)?;
        out.color = s.clone();
    }
    if let Some(s) = &p.description {
        out.description = s.clone();
    }
    if let Some(b) = p.is_single {
        out.is_single = b;
    }
    if let Some(l) = &p.label {
        out.label = check_label(l)?;
    }
    if let Some(g) = &p.group {
        out.group = check_group(g)?;
    }
    if let Some(n) = p.sort {
        out.sort = check_sort(n)?;
    }
    if let Some(n) = &p.singular {
        out.singular = check_name("singular", n)?;
    }
    if let Some(n) = &p.plural {
        out.plural = check_name("plural", n)?;
    }
    // Only a change of one of the two is checked, so a collection made before the rule (issue #1015) can still be renamed. The type
    // asked for is held to it before the switch, so the refusal names the field (issue #1089).
    if p.is_single.is_some() || p.id_type.is_some() {
        let asked = id_types::chosen(p.id_type.as_deref().unwrap_or_default(), &c.id_type)?;
        id_types::check_single(&c.collection, out.is_single, &asked)?;
        out.id_type = id_types::switched(&c.id_type, &asked)?;
    }
    if let Some(l) = &p.search_language {
        out.search_language = language::checked(l)?;
    }
    Ok(out)
}

/// The control or format a patch names: None for JSON null (the default of the type).
fn named<T>(what: &str, v: &Value, from_name: impl Fn(&str) -> Option<T>) -> ApiResult<Option<T>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.is_empty() => Ok(None),
        Value::String(s) => from_name(s).map(Some).ok_or_else(|| {
            ApiError::field(what, format!("There is no {what} \"{}\".", items::told(s)))
        }),
        _ => Err(ApiError::field(what, format!("The {what} is a name."))),
    }
}

/// The presentation of the field after the patch: a new control or format, named or given by new choices (issue #1540),
/// starts with empty options (the ones of `old` belong to the old control), unless the patch brings options with it.
/// Options that stay lose the colours of choices that are gone (issue #1783).
fn apply_presentation(f: &mut Field, old: &Field, p: &FieldPatch) -> ApiResult<()> {
    if f.choices != old.choices {
        f.drop_lost_colors();
    }
    if let Some(v) = &p.control {
        f.control = named("control", v, |id| {
            controls::shared().get(id).map(|c| c.id().to_string())
        })?;
    }
    if f.control != old.control || f.effective_control().id() != old.effective_control().id() {
        f.control_options = Value::Null;
    }
    if let Some(v) = &p.control_options {
        f.control_options = v.clone();
    }
    if let Some(v) = &p.format {
        f.format = named("format", v, |id| {
            formats::shared().get(id).map(|f| f.id().to_string())
        })?;
    }
    if f.format != old.format || f.effective_format().id() != old.effective_format().id() {
        f.format_options = Value::Null;
    }
    if let Some(v) = &p.format_options {
        f.format_options = v.clone();
    }
    Ok(())
}

/// The field of `c` after the patch, with its control and format checked and their options normalised.
/// The primary key stays read-only, optional and not unique.
pub fn apply_field(c: &Collection, old: &Field, p: &FieldPatch) -> ApiResult<Field> {
    relation_only::refuse_lost(&p.relation_properties, old)?;
    let mut f = old.clone();
    f.required = p.required.unwrap_or(f.required);
    f.readonly = p.readonly.unwrap_or(f.readonly);
    if let Some(hidden) = p.hidden {
        f.set_hidden(hidden);
    }
    f.searchable = p.searchable.unwrap_or(f.searchable);
    // A field that is no longer searched loses its words switch, and with it the index; asked for by name, it is refused below (issue #1008).
    f.full_text = p.full_text.unwrap_or(f.full_text && words::allowed(&f));
    f.unique = p.unique.unwrap_or(f.unique);
    f.index = p.index.unwrap_or(f.index);
    // The constraint of a field that becomes unique is an index: the one asked for before is not kept beside it.
    if f.unique && !old.unique && p.index.is_none() {
        f.index = false;
    }
    // Help Headla wrote, sent back translated, is saved as its English source; a person's own help is kept (review of #239).
    if let Some(s) = &p.help_text {
        f.help_text = i18n::builtin::saved_help(c, old, s);
    }
    if let Some(l) = &p.label {
        f.label = check_label(l)?;
    }
    if let Some(place) = &p.place {
        f.place = check_place(place)?;
    }
    super::layout::apply(&mut f, p)?;
    super::patch_rules::apply(&mut f, p)?;
    if let Some(c) = &p.choices {
        f.choices = parse_choices(c);
    }
    if let Some(v) = &p.default_value {
        f.default_value = v.clone();
    }
    if f.is_pk() {
        f.required = false;
        f.readonly = true;
        f.unique = false;
        f.index = false;
    }
    apply_presentation(&mut f, old, p)?;
    check_flag(&f)?;
    words::check(&f)?;
    check_field(&f)
}

#[cfg(test)]
#[path = "patch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "patch_single_tests.rs"]
mod single_tests;

#[cfg(test)]
#[path = "patch_presentation_tests.rs"]
mod presentation_tests;

#[cfg(test)]
#[path = "patch_search_tests.rs"]
mod search_tests;
