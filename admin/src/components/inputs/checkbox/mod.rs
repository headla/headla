//! Checkbox and CheckboxGroup (WAI-ARIA Authoring Practices "Checkbox"): `role="checkbox"` with
//! `aria-checked` (`mixed` for a parent of a partly chosen group), Space changes it, the label is
//! part of the button, and the box is 24 by 24 pixels. A group is a `role="group"` with a name.

use crate::components::icons;
use crate::components::listbox::Opt;
use dioxus::prelude::*;

#[component]
pub fn Checkbox(
    label: String,
    checked: bool,
    onchange: EventHandler<bool>,
    /// Neither all nor none of what it stands for is chosen (`aria-checked="mixed"`).
    #[props(default)]
    mixed: bool,
    #[props(default)] testid: String,
    #[props(default)] id: String,
    #[props(default)] disabled: bool,
    #[props(default)] readonly: bool,
    #[props(default)] invalid: bool,
    /// The id of the text that says why it is disabled (`aria-describedby`); none when empty.
    #[props(default)]
    describedby: String,
) -> Element {
    let state = if mixed {
        "mixed"
    } else if checked {
        "true"
    } else {
        "false"
    };
    rsx! {
        button {
            id: if id.is_empty() { None } else { Some(id.clone()) },
            class: if invalid { "cb invalid" } else { "cb" },
            r#type: "button",
            role: "checkbox",
            disabled,
            "aria-checked": "{state}",
            "aria-readonly": if readonly { "true" } else { "false" },
            "aria-invalid": if invalid { "true" } else { "false" },
            "aria-describedby": if describedby.is_empty() { None } else { Some(describedby.clone()) },
            "data-testid": "{testid}",
            onclick: move |_| {
                if !readonly {
                    onchange.call(!checked);
                }
            },
            span { class: "cb-box", "aria-hidden": "true",
                if mixed { {icons::icon("minus", 12)} } else if checked { {icons::icon("check", 12)} }
            }
            if !label.is_empty() {
                span { class: "cb-label", "{label}" }
            }
        }
    }
}

/// `value` with `item` added or taken out.
pub fn toggled(value: &[String], item: &str, on: bool) -> Vec<String> {
    let mut next: Vec<String> = value.iter().filter(|v| *v != item).cloned().collect();
    if on {
        next.push(item.to_string());
    }
    next
}

#[component]
pub fn CheckboxGroup(
    label: String,
    options: Vec<Opt>,
    value: Vec<String>,
    onchange: EventHandler<Vec<String>>,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
    #[props(default)] readonly: bool,
) -> Element {
    rsx! {
        div { class: "cb-group", role: "group", "aria-label": "{label}", "data-testid": "{testid}",
            for o in options.iter() {
                Checkbox {
                    key: "{o.value}",
                    label: o.label.clone(),
                    checked: value.contains(&o.value),
                    testid: "{testid}-{o.value}",
                    disabled: disabled || o.disabled,
                    readonly,
                    onchange: {
                        let (value, item) = (value.clone(), o.value.clone());
                        move |on| onchange.call(toggled(&value, &item, on))
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_adds_an_item_once_and_unchoosing_takes_it_out() {
        let none: Vec<String> = vec![];
        let one = toggled(&none, "a", true);
        assert_eq!(one, vec!["a"]);
        assert_eq!(toggled(&one, "a", true), vec!["a"], "no duplicate");
        assert_eq!(toggled(&one, "b", true), vec!["a", "b"]);
        assert_eq!(toggled(&one, "a", false), none);
        assert_eq!(toggled(&one, "z", false), vec!["a"]);
    }
}
