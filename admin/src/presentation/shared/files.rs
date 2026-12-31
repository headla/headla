//! What the file and image controls share (issue #532): the editor of a field that points to the collection of files, which
//! opens the media library in a dialog. The image control lets only pictures be chosen or uploaded.

use super::{labeled_for, Ctl};
use crate::features::files::FilePicker;
use crate::util::options::read;
use dioxus::prelude::*;

/// The options of the file controls.
#[derive(Default)]
struct Options {
    /// How many files the picker lists (24 when not set).
    limit: Option<u64>,
}

headla_wire::json_read!(Options { limit });

/// The file picker of `c` inside its label: the newest files it lists are the `limit` of the options (24 when not set, at
/// most 100), and with `images_only` only pictures.
pub fn file_editor(c: &Ctl, images_only: bool) -> Element {
    let Ctl {
        f,
        value,
        onchange,
        disabled,
        testid,
        ..
    } = c.clone();
    let limit = read::<Options>(&f.control_options)
        .limit
        .unwrap_or(24)
        .clamp(1, 100) as usize;
    let inner = rsx! { FilePicker { value, onchange, testid, disabled, required: f.required, images_only, limit } };
    labeled_for(c, inner, VNode::empty())
}
