//! The `tags` control (admin half): words that are added by typing, with suggestions to take with one press.

use crate::components::TagsInput;
use crate::i18n::t;
use crate::presentation::prelude::*;
use crate::util::options::read;

/// The options of the `tags` control.
#[derive(Default)]
struct Options {
    lowercase: bool,
    /// The most tags a person may add (none: any number).
    max_tags: Option<u64>,
    suggestions: Vec<String>,
}

headla_wire::json_read!(Options {
    lowercase: default,
    max_tags,
    suggestions: default
});

/// Words that are added by typing, with suggestions to take with one press.
#[component]
pub fn TagsControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
) -> Element {
    let Options { lowercase: lower, max_tags, suggestions } = read(&f.control_options);
    let max = max_tags.map(|n| n as usize);
    let tags = list_of(&value);
    let change = move |l: Vec<String>| {
        let l = if lower {
            l.into_iter().map(|t| t.to_lowercase()).collect()
        } else {
            l
        };
        onchange.call(kept(l, max));
    };
    let unused: Vec<String> = suggestions
        .into_iter()
        .filter(|s| !tags.contains(s))
        .collect();
    rsx! {
        TagsInput { value: tags.clone(), onchange: change, testid: "{testid}", aria_label: "{f.field}", max, readonly: disabled }
        if !disabled && !unused.is_empty() {
            div { class: "tag-suggestions", role: "group", "aria-label": t!("controls-tags-suggested-tags"),
                for s in unused {
                    button {
                        key: "{s}", class: "btn btn-default", r#type: "button", "data-testid": "{testid}-suggest-{s}",
                        onclick: {
                            let (s, tags) = (s.clone(), tags.clone());
                            move |_| {
                                let mut next = tags.clone();
                                next.push(s.clone());
                                onchange.call(kept(next, max));
                            }
                        },
                        "+ {s}"
                    }
                }
            }
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `tags` control.
    Tags: "tags"
}

impl ControlView for Tags {
    /// A read-only page lists the tags as words ("guide, schema"), not as the JSON the form keeps.
    fn summary(&self, text: &str) -> Option<Element> {
        let tags = list_of(text);
        (!tags.is_empty()).then(|| {
            let words = tags.join(", ");
            rsx! { span { "{words}" } }
        })
    }

    /// As the format writes the list: joined words would not say where a tag that holds a comma ends.
    fn exact(&self, _text: &str) -> Option<Element> {
        None
    }

    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, testid, .. } = c.clone();
        labeled(c, rsx! { TagsControl { f, value, onchange, testid, disabled } })
    }

    fn sample(&self, f: &FieldInfo) -> Option<Value> {
        sample_list(f)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("tags", "json", serde_json::json!(["rust", "web"])).options(serde_json::json!({"suggestions": ["guide", "news"]}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::drawn;

    // Closest test: `a_drawn_read_only_field_keeps_its_format_and_its_help` (read_value.rs) cannot be extended because the words of the
    // empty value come from the format of the field there, and this is what the control itself says.
    #[test]
    fn the_tags_of_a_read_only_page_are_words_and_no_tags_are_left_to_the_format() {
        fn two() -> Element {
            Tags.summary(r#"["guide","schema"]"#)
                .unwrap_or_else(VNode::empty)
        }
        assert_eq!(drawn(two).texts, ["guide, schema"]);
        for none in ["", "[]", "null"] {
            assert!(Tags.summary(none).is_none(), "{none:?}");
        }
    }
}
