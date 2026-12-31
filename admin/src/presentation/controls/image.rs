//! The `image` control (admin half): the picture a field that points to the collection of files holds. Like the file control, with the picture in
//! view, and the library shows and takes only pictures.

use crate::presentation::shared::files::file_editor;
use crate::presentation::shared::Ctl;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `image` control.
    Image: "image"
}

impl ControlView for Image {
    fn editor(&self, c: &Ctl) -> Element {
        file_editor(c, true)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("image", "m2o", serde_json::json!({"id": 1}))
    }
}
