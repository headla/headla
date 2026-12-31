//! RadioGroup and SegmentedControl (WAI-ARIA Authoring Practices "Radio Group"): a
//! `role="radiogroup"` of `role="radio"` buttons. Only the chosen one (or the first, when none is
//! chosen) is in the Tab sequence; Arrow Right and Down choose the next, Arrow Left and Up the
//! previous, around the ends, skipping disabled ones; Space chooses the focused one. A
//! SegmentedControl is the same group drawn as one joined bar.

use crate::components::focus;
use crate::components::inputs::frame::use_field_id;
use crate::components::listbox::Opt;
use dioxus::prelude::*;

/// The radio an arrow key moves to from `current`, around the ends, skipping disabled ones.
pub fn next_radio(current: usize, enabled: &[bool], key: &str) -> Option<usize> {
    let n = enabled.len();
    let forward = match key {
        "ArrowRight" | "ArrowDown" => true,
        "ArrowLeft" | "ArrowUp" => false,
        _ => return None,
    };
    (1..n)
        .map(|k| {
            if forward {
                (current + k) % n
            } else {
                (current + n - k) % n
            }
        })
        .find(|&i| enabled[i])
}

/// How a group is drawn.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Look {
    /// Round buttons with the labels beside them, one under another.
    #[default]
    Radio,
    /// One joined bar of segments.
    Segmented,
    /// Round colour swatches (the label is the name for assistive technology only).
    Swatch,
}

/// What a group is given: a [`RadioGroup`], and a [`SegmentedControl`], which is a group drawn as segments.
#[derive(Props, Clone, PartialEq)]
pub struct GroupSpec {
    pub label: String,
    pub options: Vec<Opt>,
    pub value: String,
    pub onchange: EventHandler<String>,
    /// The id of the group (empty: a new one).
    #[props(default)]
    pub id: String,
    #[props(default)]
    pub testid: String,
    #[props(default)]
    pub disabled: bool,
    #[props(default)]
    pub look: Look,
    /// The choice whose block is drawn under it (empty for none), and the block (a field of the choice).
    #[props(default)]
    pub under_value: String,
    #[props(default = VNode::empty())]
    pub under: Element,
}

/// One radio of the group.
#[derive(Props, Clone, PartialEq)]
struct OneRadio {
    group: GroupSpec,
    index: usize,
    enabled: Vec<bool>,
    tab_stop: Option<usize>,
}

#[component]
fn Radio(one: OneRadio) -> Element {
    let OneRadio {
        group: g,
        index: i,
        enabled,
        tab_stop,
    } = one;
    let (o, look, onchange) = (g.options[i].clone(), g.look, g.onchange);
    let on = g.value == o.value;
    let item = match look {
        Look::Radio => "rd",
        Look::Segmented => "seg-btn",
        Look::Swatch => "sw",
    };
    let on_key = {
        let (options, id) = (g.options.clone(), g.id.clone());
        move |e: KeyboardEvent| {
            if let Some(to) = next_radio(
                i,
                &enabled,
                &crate::i18n::arrow_for_reader(&e.key().to_string()),
            ) {
                e.prevent_default();
                onchange.call(options[to].value.clone());
                focus(&format!("{id}-{to}"));
            }
        }
    };
    rsx! {
        button {
            id: "{g.id}-{i}", class: if on { [item, "active"].join(" ") } else { item.to_string() }, r#type: "button", role: "radio",
            disabled: g.disabled || o.disabled, tabindex: if tab_stop == Some(i) { "0" } else { "-1" },
            "aria-checked": if on { "true" } else { "false" }, "data-testid": "{g.testid}-{o.value}", "data-value": "{o.value}",
            "aria-describedby": if o.description.is_empty() { None } else { Some(format!("{}-{i}-desc", g.id)) },
            title: if look == Look::Swatch { Some(o.label.clone()) } else { None },
            onclick: { let v = o.value.clone(); move |_| onchange.call(v.clone()) },
            onkeydown: on_key,
            if look == Look::Radio { span { class: "rd-dot", "aria-hidden": "true" } }
            if !o.dot.is_empty() { span { class: "lb-dot", style: "background:{o.dot}", "aria-hidden": "true" } }
            if o.description.is_empty() {
                span { class: if look == Look::Swatch { "sr-only" } else { "rd-label" }, "{o.label}" }
            } else {
                span { class: "rd-text",
                    span { class: "rd-label", "{o.label}" }
                    span { id: "{g.id}-{i}-desc", class: "rd-desc", "{o.description}" }
                }
            }
        }
        // The block that belongs to this choice (a field that the choice asks for) is drawn under it, indented to its label.
        if !g.under_value.is_empty() && g.under_value == o.value {
            div { class: "radio-under", {g.under.clone()} }
        }
    }
}

#[component]
fn Items(group: GroupSpec) -> Element {
    let enabled: Vec<bool> = group
        .options
        .iter()
        .map(|o| !o.disabled && !group.disabled)
        .collect();
    let at = group.options.iter().position(|o| o.value == group.value);
    let tab_stop = at.or_else(|| enabled.iter().position(|e| *e));
    let class = match group.look {
        Look::Radio => "radio-group",
        Look::Segmented => "segmented",
        Look::Swatch => "swatch-group",
    };
    rsx! {
        div { id: "{group.id}", class: "{class}", role: "radiogroup", "aria-label": "{group.label}", "data-testid": "{group.testid}",
            for i in 0..group.options.len() {
                Radio { key: "{group.options[i].value}", one: OneRadio { group: group.clone(), index: i, enabled: enabled.clone(), tab_stop } }
            }
        }
    }
}

#[component]
pub fn RadioGroup(props: GroupSpec) -> Element {
    let id = use_field_id(props.id.clone(), "radio");
    rsx! { Items { group: GroupSpec { id, ..props } } }
}

/// A group drawn as segments, whatever look it is given.
#[component]
pub fn SegmentedControl(props: GroupSpec) -> Element {
    let id = use_field_id(props.id.clone(), "segmented");
    rsx! { Items { group: GroupSpec { id, look: Look::Segmented, ..props } } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_to_the_next_or_previous_radio_around_the_ends() {
        let all = [true; 3];
        assert_eq!(next_radio(0, &all, "ArrowRight"), Some(1));
        assert_eq!(next_radio(0, &all, "ArrowDown"), Some(1));
        assert_eq!(
            next_radio(2, &all, "ArrowRight"),
            Some(0),
            "the last goes to the first"
        );
        assert_eq!(
            next_radio(0, &all, "ArrowLeft"),
            Some(2),
            "the first goes to the last"
        );
        assert_eq!(next_radio(1, &all, "ArrowUp"), Some(0));
        assert_eq!(next_radio(1, &all, "Enter"), None);
    }

    #[test]
    fn disabled_radios_are_skipped() {
        let some = [true, false, true];
        assert_eq!(next_radio(0, &some, "ArrowRight"), Some(2));
        assert_eq!(next_radio(2, &some, "ArrowLeft"), Some(0));
        assert_eq!(next_radio(0, &[true, false, false], "ArrowRight"), None);
        assert_eq!(
            next_radio(0, &[true], "ArrowRight"),
            None,
            "one radio has nowhere to go"
        );
    }
}
