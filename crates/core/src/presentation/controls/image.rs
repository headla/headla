//! The `image` control (issue #3): the picture a many-to-one field to the collection `files` holds: like the file control, with a preview of the picture, and only pictures can be chosen or uploaded.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{ControlScript, Script};

/// The options of the control: how many of the newest pictures its dialog lists.
pub type ImageOptions = Listed<Files>;

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[FILES_LISTED];

crate::presentation::entry::control_entry! {
    /// The `image` control.
    Image: "image", order 174,
    meta: ("Image", "A picture from the media library: choose one or upload a new one, see it and remove it again. Only pictures. For a field that points to the collection of files.", "image"),
    types: &[T::M2o],
    rank: |_, _| None,
    links_to: "files",
    place: Main,
    normalize: |options, field| normal::<ImageOptions>(options, field),
}

impl ControlScript for Image {
    /// Chosen like a file, from the same library.
    fn script(&self) -> Script {
        super::file::File.script()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_choice_for_a_link_never_the_default_and_lists_a_limited_number_of_pictures() {
        assert_lists_files(&ENTRY);
    }
}
