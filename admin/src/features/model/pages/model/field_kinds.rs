//! What a field is, before how it is stored (issue #259): the kinds a person picks from when adding a field (Text, Long text, Number, Yes/no,
//! Date, Time, Colour, Tags, Choice, Slider, ...) are the controls of the registry, each with the data type it is stored as, so a new control is
//! a new kind with no edit here. Picking one gives the field its data type, its control and, for a date, a time or a date and time, the
//! format that shows only that. The list of fields says the kind too (a Tags field is Tags, not JSON).

use crate::app::state::FieldInfo;
use headla_core::presentation::{controls, formats, OptionKind};
use headla_core::FieldType;
use serde_json::{json, Value};

/// A kind to pick: the control, as an option of the picker.
#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    /// The value of the option: `c:` and the id of the control.
    pub id: String,
    pub label: String,
    pub description: String,
    /// The data type it is stored as: the first of the control that has a column of its own.
    pub field_type: FieldType,
    pub control: String,
    /// The collection the field points at, for a kind that makes a link (Image, File: `files`); none for a plain field.
    pub links_to: Option<String>,
}

/// What picking a kind gives a field.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub field_type: FieldType,
    pub control: String,
    /// The collection the new field is linked to in the same step.
    pub links_to: Option<String>,
    /// The format and its options, when the kind asks for one (a time shows a time, not a whole date).
    pub format: Option<(String, Value)>,
}

/// Is this a data type of a plain field (a column, not a relation: its API name is not `m2o`)?
fn plain(t: FieldType) -> bool {
    t.has_column() && !t.api_name().eq("m2o")
}

/// The kinds, in the order of the controls: the plain ones and the ones that link to a fixed collection (Image, File).
pub fn kinds() -> Vec<Kind> {
    controls::shared()
        .all()
        .iter()
        .filter_map(|c| {
            let links_to = c.links_to();
            let field_type = match links_to {
                // The one type of such a control is the link.
                Some(_) => c.types().first().copied()?,
                None => c.types().iter().copied().find(|t| plain(*t))?,
            };
            Some(Kind {
                id: format!("c:{}", c.id()),
                label: c.meta().label.to_string(),
                description: c.meta().description.to_string(),
                field_type,
                control: c.id().to_string(),
                links_to: links_to.map(str::to_string),
            })
        })
        .collect()
}

/// The format that shows only what the kind is (a format with a `style` option that has the kind's own word among its choices), with that option.
fn matching_format(control: &str, field_type: FieldType) -> Option<(String, Value)> {
    formats::for_type(field_type).into_iter().find_map(|f| {
        f.options().iter().find_map(|o| match o.kind {
            OptionKind::Pick(words) if o.key == "style" && words.contains(&control) => {
                Some((f.id().to_string(), json!({ o.key: control })))
            }
            _ => None,
        })
    })
}

/// What the kind `id` gives (none: it is not a kind).
pub fn choice(id: &str) -> Option<Choice> {
    let kind = kinds().into_iter().find(|k| k.id == id)?;
    Some(Choice {
        format: matching_format(&kind.control, kind.field_type),
        field_type: kind.field_type,
        control: kind.control,
        links_to: kind.links_to,
    })
}

/// How the field list names what a field is: the control when it is not the one its data type gives (Tags, Colour, Slider), else the data type.
pub fn kind_label(f: &FieldInfo) -> String {
    let default = FieldType::from_api(&f.kind)
        .map(|t| controls::default_for(t, !f.choices.is_empty()).id())
        .unwrap_or("");
    if f.control.is_empty() || default.eq(f.control.as_str()) {
        return f.type_label();
    }
    controls::shared()
        .all()
        .iter()
        .find(|c| c.id() == f.control)
        .map_or_else(|| f.type_label(), |c| c.meta().label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(control: &str) -> Kind {
        kinds()
            .into_iter()
            .find(|k| control.eq(k.control.as_str()))
            .unwrap_or_else(|| panic!("no kind {control}"))
    }

    #[test]
    fn every_plain_control_is_a_kind_stored_as_a_type_with_a_column() {
        let all = kinds();
        assert!(all.len() >= 10);
        assert!(all.iter().all(|k| k.id.starts_with("c:")
            && !k.label.is_empty()
            && (plain(k.field_type) || k.links_to.is_some())));
        assert_eq!(kind_of("tags").field_type.api_name(), "json");
        assert_eq!(kind_of("color").field_type.api_name(), "string");
        assert_eq!(kind_of("slider").field_type.api_name(), "integer");
        assert_eq!(kind_of("date").field_type.api_name(), "dateTime");
        assert_eq!(kind_of("toggle").field_type.api_name(), "boolean");
    }

    #[test]
    fn image_and_file_are_kinds_that_make_the_field_and_its_link_to_files() {
        for (control, label) in [("image", "Image"), ("file", "File")] {
            let k = kind_of(control);
            assert_eq!(k.label, label);
            assert_eq!(k.field_type, FieldType::M2o, "{control}");
            assert_eq!(k.links_to.as_deref(), Some("files"), "{control}");
            let c = choice(&k.id).unwrap_or_else(|| panic!("no choice {control}"));
            assert_eq!(
                (c.control.as_str(), c.links_to.as_deref()),
                (control, Some("files"))
            );
        }
        assert!(kind_of("tags").links_to.is_none());
    }

    #[test]
    fn a_date_a_time_and_a_date_and_time_each_show_only_what_they_are() {
        for (control, style) in [("date", "date"), ("time", "time"), ("datetime", "datetime")] {
            let c = choice(&format!("c:{control}")).unwrap_or_else(|| panic!("{control}"));
            let (_, options) = c
                .format
                .unwrap_or_else(|| panic!("no format for {control}"));
            assert_eq!(options, json!({"style": style}), "{control}");
        }
        assert!(choice("c:tags").is_some_and(|c| c.format.is_none()));
        assert!(choice("c:nothing").is_none() && choice("string").is_none());
    }

    #[test]
    fn the_list_names_the_kind_of_a_field_that_is_not_plain_text_or_a_plain_number() {
        let field = |kind: &str, control: &str| FieldInfo {
            kind: kind.into(),
            control: control.into(),
            ..FieldInfo::default()
        };
        assert_eq!(kind_label(&field("json", "tags")), kind_of("tags").label);
        assert_eq!(
            kind_label(&field("integer", "slider")),
            kind_of("slider").label
        );
        let plain_text = field("string", "text");
        assert_eq!(kind_label(&plain_text), plain_text.type_label());
        let unset = field("string", "");
        assert_eq!(kind_label(&unset), unset.type_label());
    }
}
