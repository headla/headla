//! The form around the editor of a control: the label, the editor under it and the help text under the editor. A plain
//! function and not a component: a component that is given its children does not draw them again when
//! only they changed, and the editor changes with every value.

use super::Offered;
use crate::app::state::FieldInfo;
use dioxus::prelude::*;

/// Everything an editor of a field needs, worked out once.
#[derive(Clone)]
pub struct Ctl {
    pub f: FieldInfo,
    pub value: String,
    pub onchange: EventHandler<String>,
    /// For a relation: the items to pick from.
    pub options: Offered,
    pub disabled: bool,
    pub label: String,
    pub testid: String,
    pub help: String,
}

/// What a label needs: the words, whether the field is required, the help text, the test id, and
/// (for an editor that is a field with an id) the id the label is for and what is drawn before the words.
pub struct Heading {
    pub label: String,
    pub required: bool,
    pub description: String,
    pub testid: String,
    pub target: String,
    pub lead: Element,
}

/// The label, the editor under it and the help text under the editor (issue #1074).
pub fn labeled_with(h: Heading, inner: Element) -> Element {
    let Heading {
        label,
        required,
        description,
        testid,
        target,
        lead,
    } = h;
    rsx! {
        div { class: "field",
            if target.is_empty() {
                div { class: "label", id: "{testid}-label",
                    "{label}"
                    if required { span { class: "req", "*" } }
                }
            } else {
                label { class: "label label-lead", id: "{testid}-label", r#for: "{target}",
                    {lead}
                    "{label}"
                    if required { span { class: "req", "*" } }
                }
            }
            {inner}
            if !description.is_empty() { div { class: "description", "{description}" } }
        }
    }
}

/// An editor inside its label and help text.
pub fn labeled(c: &Ctl, inner: Element) -> Element {
    labeled_with(heading(c, String::new(), VNode::empty()), inner)
}

/// The same for an editor that is a field with an id: the label is for it, and `lead` (the icon of the
/// related collection, for a relation) is drawn before the words.
pub fn labeled_for(c: &Ctl, inner: Element, lead: Element) -> Element {
    labeled_with(heading(c, format!("{}-input", c.testid), lead), inner)
}

/// The heading of the editor of `c`: its label, required mark and help, for the input with the id `target` (none when empty).
fn heading(c: &Ctl, target: String, lead: Element) -> Heading {
    Heading {
        label: c.label.clone(),
        required: c.f.required,
        description: c.help.clone(),
        testid: c.testid.clone(),
        target,
        lead,
    }
}
