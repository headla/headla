//! Reading the options of a control (`FieldInfo::control_options`, which the API sends complete, with
//! every default filled in) and the values of the list controls. Pure code, unit-tested.

use crate::app::state::FieldInfo;
use crate::components::Opt;
use crate::i18n::t;
use serde_json::Value;

use crate::util::options::read;
use serde_json::Map;

/// The options of the controls that list choices, words or tags.
#[derive(Default)]
struct ChoiceOptions {
    /// `vertical` puts the choices in a column; the default is a row.
    layout: String,
    /// The colour of the dot before a choice, by choice.
    colors: Map<String, Value>,
    suggestions: Vec<String>,
    /// The most choices a person may pick (none: any number).
    max: Option<u64>,
}

headla_wire::json_read!(ChoiceOptions {
    layout: default,
    colors: default,
    suggestions: default,
    max
});

/// The most choices a person may pick in the field, when its options set one.
pub fn max_choices(f: &FieldInfo) -> Option<usize> {
    read::<ChoiceOptions>(&f.control_options)
        .max
        .map(|n| n as usize)
}

/// The options of the text controls (`text`, `long-text`, `slug`).
#[derive(Default)]
pub struct TextOptions {
    /// The hint in the empty box.
    pub placeholder: String,
    /// The most characters a person may type (none: any number).
    pub max_length: Option<u64>,
    /// The height of a long text in rows (6 when not set).
    pub rows: Option<u64>,
}

headla_wire::json_read!(TextOptions {
    placeholder: default,
    max_length,
    rows
});

impl TextOptions {
    pub fn of(f: &FieldInfo) -> TextOptions {
        read(&f.control_options)
    }
}

/// The hint of an empty text area: the one of the field's options, else a plain one that says what to do; none where nobody can write.
pub fn writing_hint(own: &str, disabled: bool) -> String {
    if disabled || !own.is_empty() {
        own.to_string()
    } else {
        t!("controls-shared-write-here")
    }
}

/// Are the choices of a control laid out in a row (the default), not in a column (`layout` is `vertical`)?
pub fn in_a_row(f: &FieldInfo) -> bool {
    read::<ChoiceOptions>(&f.control_options).layout != "vertical"
}

/// The colour of a dot before a choice: the colour variable of the admin; grey is the muted text colour.
pub fn dot_of(colour: &str) -> String {
    match colour {
        "green" | "blue" | "orange" | "red" | "violet" => format!("var(--{colour})"),
        _ => "var(--gray-5)".to_string(),
    }
}

/// The choices of a field as options: the words are the label, and a colour of the options of the
/// control becomes a dot before it (the colour is never alone: the words stay).
pub fn choice_opts(f: &FieldInfo) -> Vec<Opt> {
    let colors = read::<ChoiceOptions>(&f.control_options).colors;
    f.choices
        .iter()
        .map(|c| {
            let opt = Opt::new(c, f.value_text(c));
            match colors.get(c).and_then(Value::as_str) {
                Some(colour) => opt.dot(&dot_of(colour)),
                None => opt,
            }
        })
        .collect()
}

/// Several values as the text the form keeps, from a change of the list: at most `max` of them.
pub fn kept(list: Vec<String>, max: Option<usize>) -> String {
    let list: Vec<String> = match max {
        Some(m) if list.len() > m => list.into_iter().take(m).collect(),
        _ => list,
    };
    list_text(&list)
}

/// Up to `n` words for the sample of a list control: the choices of the field, else its suggested
/// tags, else "first" and "second".
pub fn sample_words(f: &FieldInfo, n: usize) -> Vec<String> {
    let own: Vec<String> = if f.choices.is_empty() {
        read::<ChoiceOptions>(&f.control_options).suggestions
    } else {
        f.choices.clone()
    };
    let mut all = if own.is_empty() {
        vec!["first".to_string(), "second".to_string()]
    } else {
        own
    };
    all.truncate(n);
    all
}

/// The sample value of a control whose value is a list of words: two words (see [`sample_words`]), for a JSON field only.
pub fn sample_list(f: &FieldInfo) -> Option<Value> {
    (f.kind == "json").then(|| Value::from(sample_words(f, 2)))
}

/// The words of a list value kept as text in the form (`["a","b"]`).
pub fn list_of(text: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(text.trim()).unwrap_or_default()
}

/// A list as the text the form keeps.
pub fn list_text(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_empty_text_area_says_what_to_do_unless_nobody_can_write_in_it() {
        assert_eq!(writing_hint("Two lines", false), "Two lines");
        assert_eq!(writing_hint("", false), "Write your text here");
        assert_eq!(writing_hint("", true), "");
    }

    #[test]
    fn options_are_read_as_the_shape_of_the_entry_with_a_default_for_what_is_missing() {
        let v =
            json!({"layout": "vertical", "colors": {"live": "green"}, "suggestions": ["a", "b"]});
        let o: ChoiceOptions = read(&v);
        assert_eq!(
            (o.layout.as_str(), o.suggestions),
            ("vertical", vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!(o.colors.get("live").and_then(Value::as_str), Some("green"));
        let none: ChoiceOptions = read(&json!({}));
        assert!(none.layout.is_empty() && none.colors.is_empty() && none.suggestions.is_empty());
        let wrong: ChoiceOptions = read(&json!({"layout": 5}));
        assert!(
            wrong.layout.is_empty(),
            "options of the wrong type are the defaults"
        );
        let mixed: ChoiceOptions =
            read(&json!({"layout": "vertical", "colors": null, "suggestions": 5, "max": 3}));
        assert_eq!(
            (mixed.layout.as_str(), mixed.max),
            ("vertical", Some(3)),
            "one bad member does not lose the others"
        );
        let not_an_object: ChoiceOptions = read(&Value::Null);
        assert!(
            not_an_object.colors.is_empty(),
            "options that are not an object have no member"
        );
        let mut put = Value::Null;
        crate::util::options::put_text(&mut put, "layout", "vertical".into());
        assert_eq!(read::<ChoiceOptions>(&put).layout, "vertical");
    }

    #[test]
    fn a_choice_with_a_colour_gets_a_dot_and_keeps_its_words() {
        let f = FieldInfo {
            choices: vec!["live".into(), "draft".into()],
            control_options: json!({"colors": {"live": "green"}}),
            ..FieldInfo::default()
        };
        let opts = choice_opts(&f);
        assert_eq!(
            (opts[0].label.as_str(), opts[0].dot.as_str()),
            ("Live", "var(--green)")
        );
        assert_eq!(
            (opts[1].label.as_str(), opts[1].dot.as_str()),
            ("Draft", "")
        );
        assert_eq!(dot_of("grey"), "var(--gray-5)");
    }

    #[test]
    fn a_list_keeps_at_most_the_number_it_may_have() {
        let l = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
        assert_eq!(kept(l(2), Some(3)), "[\"0\",\"1\"]");
        assert_eq!(kept(l(5), Some(3)), "[\"0\",\"1\",\"2\"]");
        assert_eq!(kept(l(0), None), "[]");
    }

    #[test]
    fn a_list_is_kept_as_json_text_and_a_broken_one_is_empty() {
        let list = vec!["a b".to_string(), "c\"d".to_string()];
        assert_eq!(list_of(&list_text(&list)), list);
        assert!(list_of("").is_empty() && list_of("nope").is_empty() && list_of("[1]").is_empty());
        assert_eq!(list_text(&[]), "[]");
    }

    // A new test (issue #532): the closest is `a_list_is_kept_as_json_text_and_a_broken_one_is_empty`, which reads list text; this
    // one checks the sample value the list controls share, which only a JSON field has.
    #[test]
    fn a_list_control_samples_two_words_and_only_for_a_json_field() {
        let mut f = FieldInfo {
            kind: "json".into(),
            choices: vec!["web".into(), "mail".into(), "print".into()],
            ..FieldInfo::default()
        };
        assert_eq!(sample_list(&f), Some(json!(["web", "mail"])));
        f.choices.clear();
        assert_eq!(sample_list(&f), Some(json!(["first", "second"])));
        f.kind = "string".into();
        assert_eq!(sample_list(&f), None);
    }
}
