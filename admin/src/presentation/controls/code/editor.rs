//! The code control: text in a monospace editor with line numbers. For JSON it says at once whether
//! the text parses (a polite status, so a screen reader hears it, not only sees a colour) and has a
//! button that writes it out with indentation. There is no syntax highlighter: the language only
//! decides the checks. Tab moves on to the next control like everywhere (no keyboard trap, WCAG 2.2
//! SC 2.1.2).

use crate::i18n::{isolate, t};
use crate::platform::dom::autosize;
use crate::util::unique_id;
use dioxus::prelude::*;

/// What the text of a JSON editor is: empty, valid (with the indented form) or broken (with why).
#[derive(Debug, PartialEq, Clone)]
pub enum Json {
    Empty,
    Valid(String),
    Broken(String),
}

/// Read `text` as JSON.
pub fn json_state(text: &str) -> Json {
    if text.trim().is_empty() {
        return Json::Empty;
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(v) => Json::Valid(serde_json::to_string_pretty(&v).unwrap_or_default()),
        Err(e) => Json::Broken(e.to_string()),
    }
}

/// The numbers of the lines of `text`, one on each line (at least one).
pub fn line_numbers(text: &str) -> String {
    (1..=text.split('\n').count().max(1))
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The line under the editor: whether the JSON parses, and the button that indents it.
#[component]
fn JsonStatus(
    id: String,
    state: Json,
    value: String,
    testid: String,
    disabled: bool,
    onchange: EventHandler<String>,
) -> Element {
    rsx! {
        div { id: "{id}", class: "code-status", role: "status",
            match &state {
                Json::Empty => rsx! {},
                Json::Valid(pretty) => rsx! {
                    span { class: "dimmed", "data-testid": "{testid}-valid", {t!("controls-editor-valid-json")} }
                    if !disabled && *pretty != value {
                        button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "{testid}-format",
                            onclick: {
                                let pretty = pretty.clone();
                                move |_| onchange.call(pretty.clone())
                            },
                            {t!("common-format")}
                        }
                    }
                },
                Json::Broken(why) => rsx! { span { class: "error-text", "data-testid": "{testid}-broken", {t!("controls-editor-not-valid-json", why = isolate(why))} } },
            }
        }
    }
}

#[component]
pub fn CodeEditor(
    value: String,
    onchange: EventHandler<String>,
    label: String,
    #[props(default = "plain".to_string())] language: String,
    #[props(default = true)] numbers: bool,
    #[props(default = 10)] rows: u32,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
) -> Element {
    let id = use_hook(|| unique_id("code"));
    let (grow, grow_again, grow_input) = (id.clone(), id.clone(), id.clone());
    use_effect(move || autosize(&grow));
    let state = if language == "json" {
        json_state(&value)
    } else {
        Json::Empty
    };
    let gutter = line_numbers(&value);
    let broken = matches!(state, Json::Broken(_));
    rsx! {
        div { class: "code-editor", "data-testid": "{testid}", "data-language": "{language}",
            div { class: "code-box",
                if numbers { pre { class: "code-gutter", "aria-hidden": "true", "{gutter}" } }
                textarea {
                    id: "{id}", class: "textarea mono code-area", wrap: "off", spellcheck: "false", rows: "{rows}",
                    "aria-label": "{label}", "aria-invalid": if broken { "true" } else { "false" },
                    "aria-describedby": "{id}-status", "data-testid": "{testid}-area",
                    readonly: disabled, value: "{value}",
                    onmounted: move |_| autosize(&grow_again),
                    oninput: move |e| {
                        onchange.call(e.value());
                        autosize(&grow_input);
                    },
                }
            }
            JsonStatus { id: "{id}-status", state, value: value.clone(), testid: "{testid}", disabled, onchange }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_empty_valid_with_its_indented_form_or_broken_with_the_reason() {
        assert_eq!(json_state("  "), Json::Empty);
        assert_eq!(
            json_state("{\"a\":1}"),
            Json::Valid("{\n  \"a\": 1\n}".into())
        );
        assert!(matches!(json_state("{oops"), Json::Broken(why) if why.contains("line 1")));
    }

    #[test]
    fn every_line_has_a_number() {
        assert_eq!(line_numbers(""), "1");
        assert_eq!(line_numbers("a\nb\n"), "1\n2\n3");
    }
}
