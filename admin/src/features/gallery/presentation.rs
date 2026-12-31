//! The controls and the formats in the components gallery: one card each, with one demo for every entry
//! of the two registries (`crate::presentation`). The demos come from the entries themselves
//! (`ControlView::gallery`, `FormatView::gallery`), so a new control or format shows up here without an
//! edit, and an entry without a gallery entry does not compile.

use super::{Demo, Section};
use crate::app::state::AppState;
use crate::features::auth::{self, SignInDemo};
use crate::features::model::form_text;
use crate::presentation::controls::{self, FieldControl};
use crate::presentation::formats;
use crate::presentation::relations;
use crate::presentation::{DefineCtx, RelationInfo};
use dioxus::prelude::*;
use headla_core::presentation as core;

/// One control, editable, on its own sample.
#[component]
fn ControlDemo(id: String) -> Element {
    let gallery = controls::view(&id).gallery();
    let label = core::controls::shared()
        .get(&id)
        .map_or(id.clone(), |c| c.meta().label.to_string());
    let mut value = use_signal(|| form_text(&gallery.field, &gallery.value));
    rsx! {
        Demo { title: label,
            FieldControl { f: gallery.field, value: value(), options: gallery.items, disabled: false, onchange: move |v: String| value.set(v) }
        }
    }
}

/// One format, as a table cell on its own sample.
#[component]
fn FormatDemo(id: String) -> Element {
    let gallery = formats::view(&id).gallery();
    let label = core::formats::shared()
        .get(&id)
        .map_or(id.clone(), |f| f.meta().label.to_string());
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let shown = formats::cell(&schema, &gallery.field, &gallery.value);
    rsx! {
        Demo { title: label,
            div { class: "preview-cell", {shown} }
        }
    }
}

/// One relation kind: the form that defines a relation of it, and the diagram of the relation the form describes.
#[component]
fn RelationDemo(id: String) -> Element {
    let view = relations::view(&id);
    let gallery = view.gallery();
    let label =
        headla_core::model::recipes::kind(&id).map_or(id.clone(), |k| k.meta().label.to_string());
    let mut draft = use_signal(|| gallery.info.clone());
    let form = view.define_form(&DefineCtx {
        owner: gallery.info.owner.clone(),
        targets: gallery.targets.clone(),
        draft: draft(),
        onchange: EventHandler::new(move |v: RelationInfo| draft.set(v)),
        testid: format!("relation-target-{id}"),
    });
    let diagram = view.diagram(&draft());
    rsx! {
        Demo { title: label,
            div { class: "rel-demo", "data-testid": "relation-demo-{id}", {form} {diagram} }
        }
    }
}

/// The three cards: every control, every format and every relation kind of the registries.
#[component]
pub fn PresentationSections() -> Element {
    rsx! {
        Section { id: "controls", title: "Controls", note: "How the value of a field is edited: one demo for every control of the registry.",
            for id in core::controls::shared().ids() {
                ControlDemo { key: "{id}", id: id.to_string() }
            }
        }
        Section { id: "formats", title: "Formats", note: "How the value of a field is shown in a table: one demo for every format of the registry.",
            for id in core::formats::shared().ids() {
                FormatDemo { key: "{id}", id: id.to_string() }
            }
        }
        Section { id: "signin", title: "Sign-in methods", note: "What the sign-in page draws for each sign-in method of the registry (these do nothing here).",
            for (id, label) in auth::sign_in_labels() {
                Demo { key: "{id}", title: label,
                    SignInDemo { id: id.clone() }
                }
            }
        }
        Section { id: "relations", title: "Relations", note: "How a relation is defined and drawn: the form and the diagram of every relation kind of the registry.",
            for id in relations::shared().ids() {
                RelationDemo { key: "{id}", id: id.to_string() }
            }
        }
    }
}
