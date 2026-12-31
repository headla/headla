//! The `tags` control: a list of words, stored as a list.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, Typed};
use crate::presentation::values::{count, words};
use serde_json::json;

/// The most words a tags field suggests.
pub const MAX_SUGGESTIONS: usize = 200;
/// The longest tag, in characters.
pub const MAX_TAG_LEN: usize = 100;

/// Tags: words to suggest, and limits.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct TagsOptions {
    pub suggestions: Vec<String>,
    pub lowercase: bool,
    pub max_tags: Option<u32>,
}

impl Check for TagsOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        if self.suggestions.len() > MAX_SUGGESTIONS {
            return Err(format!("At most {MAX_SUGGESTIONS} suggestions."));
        }
        for s in &self.suggestions {
            short("a suggestion", s, MAX_TAG_LEN)?;
        }
        self.max_tags
            .map_or(Ok(()), |n| within("max_tags", n, 1, 1000))
    }
}

/// Tags: words, trimmed, at most [`MAX_TAG_LEN`] characters, no repeats; lower case when asked to.
fn clean(v: &Value, opts: &Value) -> Result<Value, String> {
    let lower = opts["lowercase"].as_bool().unwrap_or(false);
    let mut out: Vec<String> = vec![];
    for w in words(v, "words")? {
        if w.chars().count() > MAX_TAG_LEN {
            return Err(format!("takes tags of at most {MAX_TAG_LEN} characters"));
        }
        let w = if lower { w.to_lowercase() } else { w };
        if !out.contains(&w) {
            out.push(w);
        }
    }
    count(&out, &json!({"max": opts["max_tags"]}), "max")?;
    Ok(json!(out))
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
        option("suggestions", "Suggested tags", OptionKind::List).hint("news, sport"),
        option("lowercase", "Lower case", OptionKind::Bool(false)),
        option("max_tags", "Most tags", OptionKind::Int),
    ];

crate::presentation::entry::control_entry! {
    /// The `tags` control.
    Tags: "tags", order 160,
    meta: ("Tags", "A list of words, stored as a list; the words may be suggested.", "tags"),
    types: &[T::Json],
    rank: |_, _| None,
    list: true,
    normalize: |options, field| normal::<TagsOptions>(options, field),
    check: |value, options, _, _| clean(&value, options),
}

impl ControlScript for Tags {
    fn script(&self) -> Script {
        Script {
            shows: "[data-testid={id}]",
            first: Sample { acts: &[Type("Rust"), Key("Enter")], shown: "Rust", stored: "[\"Rust\"]" },
            second: Sample { acts: &[Type("Go"), Key("Enter")], shown: "Rust Go", stored: "[\"Rust\", \"Go\"]" },
            keys: Sample { acts: &[Type("Go"), Key("Enter")], shown: "Go", stored: "[\"Go\"]" },
            clear: &[Click("[data-testid={id}-input]"), Key("Backspace")],
            ..Script::typed(Setup::Field(T::Json), "[data-testid={id}-input]", Typed(&[], "", "null"), Typed(&[], "", "null"))
        }
        .skip(&[
            ("retype", "every Enter adds a tag; select-all only takes the word that is being typed"),
            ("invalid", "any word is a tag"),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_trimmed_unique_and_counted() {
        let field = FieldCtx { field_type: T::Json, choices: &[] };
        let opts = ENTRY.normalize(&json!({"lowercase": true, "max_tags": 3}), &field).unwrap_or_default();
        let env = CleanEnv::default();
        let check = |v: Value| ENTRY.check_value(v, &opts, &field, &env);
        assert_eq!(check(json!([" Rust ", "rust", "Web"])), Ok(json!(["rust", "web"])));
        for bad in [json!("rust"), json!([1]), json!(["a", "b", "c", "d"]), json!([" "])] {
            assert!(check(bad.clone()).is_err(), "{bad}");
        }
        assert!(ENTRY.normalize(&json!({"max_tags": 0}), &field).unwrap_err().contains("max_tags"));
        assert!(ENTRY.is_list());
    }
}
