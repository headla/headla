//! The `slug` control (issue #278): one line that is a slug, the part of an address that names a thing. The box turns what is typed into
//! lower-case letters and digits joined by single hyphens (`presentation::slug`), and the server holds the stored value to the same pattern.
//! A field can follow another field (`follows`, for example `title`) until a person edits it by hand.

use crate::presentation::entry::prelude::*;
use crate::model::MAX_KEY_LEN;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};
use crate::presentation::slug::is_slug;
use crate::presentation::values::length;

/// The options of a slug.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SlugOptions {
    pub placeholder: String,
    pub max_length: Option<u32>,
    /// The key of the field this one follows while nobody has edited it (empty: none).
    pub follows: String,
}

impl Check for SlugOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        // The placeholder first, as before the shared check (issue #532): the first fault named stays the same.
        short("placeholder", &self.placeholder, MAX_PLACEHOLDER_LEN)?;
        short("follows", &self.follows, MAX_KEY_LEN)?;
        if !self
            .follows
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err("follows is the key of a field: lower-case letters, digits and _.".into());
        }
        check_text(&self.placeholder, None, self.max_length, 100_000)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    PLACEHOLDER,
    MAX_LENGTH,
    option("follows", "Follows the field", OptionKind::Text).names_field(&[]),
];

/// A slug written to the field: within the longest text, and lower-case letters and digits joined by single hyphens.
fn check_slug(value: Value, options: &Value) -> Result<Value, String> {
    length(&value, options)?;
    match value.as_str() {
        Some(text) if !is_slug(text) => Err(
            "A slug has lower-case letters and digits joined by single hyphens, such as hello-world".into(),
        ),
        _ => Ok(value),
    }
}

crate::presentation::entry::control_entry! {
    /// The `slug` control. Never the default of a type: a slug is a choice a person makes for a field.
    Slug: "slug", order 15,
    meta: ("Page address", "The end of a page address (a slug): lower-case letters and digits joined by hyphens.", "link"),
    types: &[T::String],
    rank: |_, _| None,
    place: Main,
    normalize: |options, field| normal::<SlugOptions>(options, field),
    check: |value, options, _, _| check_slug(value, options),
}

impl ControlScript for Slug {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::String),
            BOX,
            Typed(&[Type("Check One")], "check-one", "\"check-one\""),
            Typed(&[Type("Retyped")], "retyped", "\"retyped\""),
        )
        .skip(&[("invalid", "every text is turned into a slug while it is typed, and the box shows the slug")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: FieldCtx = FieldCtx {
        field_type: T::String,
        choices: &[],
    };

    #[test]
    fn defaults_are_filled_in_and_a_follows_has_to_be_a_key() {
        assert_eq!(
            ENTRY.normalize(&Value::Null, &FIELD),
            Ok(json!({"placeholder": "", "max_length": null, "follows": ""}))
        );
        assert!(ENTRY.normalize(&json!({"follows": "title"}), &FIELD).is_ok());
        assert!(ENTRY.normalize(&json!({"follows": "Title Case"}), &FIELD).is_err());
        assert!(ENTRY.normalize(&json!({"max_length": 0}), &FIELD).is_err());
    }

    #[test]
    fn the_server_holds_a_value_to_the_pattern_the_box_makes_and_the_length() {
        let env = CleanEnv::default();
        let check = |v: Value, o: Value| ENTRY.check_value(v, &o, &FIELD, &env);
        assert!(check(json!("getting-started"), json!({})).is_ok());
        assert!(check(json!(""), json!({})).is_ok(), "empty is for the required rule");
        assert!(check(Value::Null, json!({})).is_ok());
        for bad in ["Getting Started", "getting started", "a_b", "-a", "a-", "a--b", "ünï", "a.b"] {
            assert!(check(json!(bad), json!({})).is_err(), "{bad}");
        }
        assert!(check(json!("abcd"), json!({"max_length": 3})).is_err());
    }

    #[test]
    fn it_is_for_strings_and_never_the_default() {
        assert_eq!(ENTRY.types(), &[T::String]);
        assert_eq!(ENTRY.default_rank(T::String, false), None);
    }
}
