//! The components gallery at `/admin/components`: every shared component in every state (normal, disabled,
//! read-only, invalid, open, under the pointer), the actions, the feedback, the overlays and the navigation included,
//! for superusers only and linked from nowhere. The
//! self-test opens it to check each popover with axe-core and to take the screenshots, and a
//! person building a page can see what is there before making another one.

mod actions;
mod choose;
mod dates;
mod feedback;
mod navigation;
mod numbers;
mod overlays;
mod presentation;
mod switches;
mod table;
mod text;

use crate::app::state::AppState;
use crate::components::PageHead;
use dioxus::prelude::*;

/// One component in one state: a label and the component. `room` adds a class that gives an overlay the room it opens into.
#[component]
pub fn Demo(title: String, children: Element, #[props(default)] room: String) -> Element {
    rsx! {
        div { class: "demo {room}",
            div { class: "demo-label", "{title}" }
            {children}
        }
    }
}

/// A control under a field label, as a form shows it (issue #403): the label (tied to the control by `for_id`, or naming a group of
/// boxes that has its own name), a description between the label and the control, and a message under the control, in one field.
#[component]
pub fn Labelled(
    label: String,
    #[props(default)] for_id: String,
    #[props(default)] description: String,
    #[props(default)] error: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "field",
            if for_id.is_empty() {
                div { class: "label", "{label}" }
            } else {
                label { class: "label", r#for: "{for_id}", "{label}" }
            }
            {children}
            if !description.is_empty() { div { class: "description", "{description}" } }
            if !error.is_empty() { p { class: "field-error", "{error}" } }
        }
    }
}

/// A card for one component with all of its states.
#[component]
pub fn Section(id: String, title: String, note: String, children: Element) -> Element {
    rsx! {
        section { class: "card gallery-section", "data-testid": "gallery-{id}",
            h2 { class: "card-title", "{title}" }
            p { class: "dimmed small", style: "margin:0 0 0.75rem", "{note}" }
            div { class: "demo-grid", {children} }
        }
    }
}

#[component]
pub fn GalleryPage() -> Element {
    let st = use_context::<AppState>();
    let superuser = st.me.read().as_ref().is_some_and(|m| m.superuser);
    if !superuser {
        return rsx! { div { class: "empty", "data-testid": "gallery-denied", "Only superusers can see the components." } };
    }
    rsx! {
        PageHead {
            title: "Components",
            subtitle: "Every shared component in every state: normal, disabled, read-only, invalid, open and under the pointer.",
        }
        div { class: "gallery", "data-testid": "gallery",
            choose::ChooseSections {}
            dates::DateSections {}
            switches::SwitchSections {}
            numbers::NumberSections {}
            text::TextSections {}
            presentation::PresentationSections {}
            actions::ActionSections {}
            table::TableSections {}
            feedback::FeedbackSections {}
            overlays::OverlaySections {}
            navigation::NavigationSections {}
        }
    }
}

pub mod routes;
