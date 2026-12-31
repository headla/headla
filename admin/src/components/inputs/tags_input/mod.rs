//! TagsInput: free-text chips. A tag is added with Enter or a comma (or by pasting a list), the
//! last one is taken out with Backspace on an empty field, each chip has a remove button with a
//! name. Tags are trimmed and a tag already there (in any case) is not added twice. A click anywhere in the box goes to the text
//! field, which takes no line of its own under the chips until its text needs one.

use crate::components::icons;
use crate::components::inputs::frame::field_props;
use crate::i18n::{isolate, t};
use crate::platform::focus;
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;

/// The tags in `text`: split at commas, semicolons and new lines, trimmed, empty ones dropped.
pub fn split_tags(text: &str) -> Vec<String> {
    text.split([',', ';', '\n'])
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

/// `tags` with `new` added: no duplicates (any case), at most `max` tags when given.
pub fn added(tags: &[String], new: &[String], max: Option<usize>) -> Vec<String> {
    let mut next = tags.to_vec();
    for t in new {
        let dup = next.iter().any(|x| x.to_lowercase() == t.to_lowercase());
        if !dup && max.is_none_or(|m| next.len() < m) {
            next.push(t.clone());
        }
    }
    next
}

/// `tags` with the text `typed` in the field, which is not yet a tag.
pub fn tags_with_typed(tags: &[String], typed: &str) -> Vec<String> {
    added(tags, &split_tags(typed), None)
}

field_props! {
    /// What a TagsInput is given.
    pub struct TagsProps {
        pub value: Vec<String>,
        pub onchange: EventHandler<Vec<String>>,
        #[props(default = t!("components-tags-input-add-tag").to_string())]
        pub placeholder: String,
        #[props(default)]
        pub max: Option<usize>,
        /// The text typed and not yet a tag, held by a caller that counts it too; none: the field holds it itself.
        #[props(default)]
        pub typed: Option<Signal<String>>,
        /// The ids of the texts that describe the text field, such as its help and what is wrong (`aria-describedby`); none when empty.
        #[props(default)]
        pub describedby: String,
        /// The tags that are refused: their chips are marked.
        #[props(default)]
        pub wrong: Vec<String>,
    }
}

/// The chips, each with a button that takes it out.
#[component]
fn Chips(tags: TagsProps) -> Element {
    let TagsProps {
        value,
        onchange,
        testid,
        disabled,
        readonly,
        wrong,
        ..
    } = tags;
    rsx! {
        for (i, tag) in value.iter().enumerate() {
            span { key: "{tag}", class: if wrong.contains(tag) { "chip invalid" } else { "chip" },
                "{tag}"
                if !disabled && !readonly {
                    button { class: "icon-tip", r#type: "button", "aria-label": t!("components-tags-input-remove", tag = isolate(tag)), "data-testid": "{testid}-remove-{i}",
                        onclick: {
                            let value = value.clone();
                            move |e: MouseEvent| {
                                e.stop_propagation(); // not a click on the box, which would open the keyboard of a phone
                                let mut next = value.clone();
                                next.remove(i);
                                onchange.call(next);
                            }
                        },
                        {icons::icon("x", 16)}
                    }
                }
            }
        }
    }
}

/// Commit the typed text as tags, then empty the field.
fn committer(p: &TagsProps, text: Signal<String>) -> EventHandler<String> {
    let (value, max, onchange) = (p.value.clone(), p.max, p.onchange);
    let mut text = text;
    EventHandler::new(move |raw: String| {
        let new = split_tags(&raw);
        if !new.is_empty() {
            onchange.call(added(&value, &new, max));
        }
        text.set(String::new());
    })
}

/// What Enter and Backspace do in the text field.
fn on_key_for(
    p: &TagsProps,
    text: Signal<String>,
    commit: EventHandler<String>,
) -> EventHandler<KeyboardEvent> {
    let (value, onchange) = (p.value.clone(), p.onchange);
    EventHandler::new(move |e: KeyboardEvent| match e.key() {
        Key::Enter => {
            e.prevent_default();
            // Read the text first: a borrow held while `commit` writes the signal would panic.
            let typed = text.peek().clone();
            commit.call(typed);
        }
        Key::Backspace if text.peek().is_empty() && !value.is_empty() => {
            onchange.call(value[..value.len() - 1].to_vec());
        }
        _ => {}
    })
}

#[component]
pub fn TagsInput(props: TagsProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("tags")
        } else {
            given
        }
    });
    let own = use_signal(String::new);
    let mut text = props.typed.unwrap_or(own);
    let commit = committer(&props, text);
    let class = box_class(
        "field-box tags-box",
        props.invalid,
        props.disabled,
        props.readonly,
    );
    let name = if props.aria_label.is_empty() {
        t!("components-tags-input-tags").to_string()
    } else {
        props.aria_label.clone()
    };
    let to_text = {
        let id = id.clone();
        move |_| focus::focus(&id)
    };
    rsx! {
        div { class, role: "group", "aria-label": "{name}", "data-testid": "{props.testid}", onclick: to_text,
            Chips { tags: props.clone() }
            input {
                id: "{id}", class: "field-input tags-text", r#type: "text", autocomplete: "off",
                placeholder: if props.value.is_empty() { props.placeholder.clone() } else { String::new() },
                disabled: props.disabled, readonly: props.readonly, "aria-label": t!("components-tags-input-new-tag"),
                "aria-describedby": (!props.describedby.is_empty()).then(|| props.describedby.clone()),
                "aria-invalid": if props.invalid { "true" } else { "false" }, "data-testid": "{props.testid}-input", value: "{text}",
                oninput: move |e: FormEvent| {
                    let t = e.value();
                    if t.contains([',', ';', '\n']) { commit.call(t) } else { text.set(t) }
                },
                onkeydown: on_key_for(&props, text, commit),
                onblur: move |_| {
                    let typed = text.peek().clone();
                    commit.call(typed);
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_pasted_list_splits_at_commas_semicolons_and_lines() {
        assert_eq!(split_tags("a, b;c\nd"), tags(&["a", "b", "c", "d"]));
        assert_eq!(split_tags("  one  "), tags(&["one"]));
        assert_eq!(split_tags(" , ;"), Vec::<String>::new());
        assert_eq!(split_tags("two words, x"), tags(&["two words", "x"]));
    }

    #[test]
    fn tags_are_not_added_twice_in_any_case_and_the_limit_holds() {
        let have = tags(&["Guide"]);
        assert_eq!(
            added(&have, &tags(&["guide", "news"]), None),
            tags(&["Guide", "news"])
        );
        assert_eq!(
            added(&have, &tags(&["a", "b", "c"]), Some(2)),
            tags(&["Guide", "a"])
        );
        assert_eq!(added(&[], &tags(&["x", "x"]), None), tags(&["x"]));
    }
}
