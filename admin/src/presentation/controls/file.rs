//! The `file` control (admin half): the file a field that points to the collection of files holds. It shows the file's name (and its picture, when it
//! is one), and its buttons open the media library in a dialog, where a file is chosen or uploaded, or take the file away.

use crate::presentation::shared::files::file_editor;
use crate::presentation::shared::Ctl;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `file` control.
    File: "file"
}

impl ControlView for File {
    fn editor(&self, c: &Ctl) -> Element {
        file_editor(c, false)
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("file", "m2o", serde_json::json!({"id": 1}))
    }
}
