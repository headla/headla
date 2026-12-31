//! The `file` control (issue #3): the file a many-to-one field to the collection `files` holds, chosen from the media library or uploaded on the spot, shown with its name, and removed again.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup};

/// The options of the control: how many of the newest files its dialog lists.
pub type FileOptions = Listed<Files>;

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[FILES_LISTED];

crate::presentation::entry::control_entry! {
    /// The `file` control.
    File: "file", order 175,
    meta: ("File", "A file from the media library: choose one or upload a new one, see its name and remove it again. For a field that points to the collection of files.", "file"),
    types: &[T::M2o],
    rank: |_, _| None,
    links_to: "files",
    place: Main,
    normalize: |options, field| normal::<FileOptions>(options, field),
}

impl ControlScript for File {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Files,
            "[data-testid={id}-name]",
            [
                Sample { acts: &[Click("[data-testid={id}-choose]"), Pick("[role=dialog] .media-tile", "one")], shown: "one", stored: "\"one.png\"" },
                Sample { acts: &[Click("[data-testid={id}-choose]"), Pick("[role=dialog] .media-tile", "two")], shown: "two", stored: "\"two.png\"" },
                Sample { acts: &[Key("Enter"), Key("Tab"), Key("Tab"), Key("Enter")], shown: "one|two", stored: "\"one.png\"|\"two.png\"" },
            ],
            &[Click("[data-testid={id}-remove]")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_choice_for_a_link_never_the_default_and_lists_a_limited_number_of_files() {
        assert_lists_files(&ENTRY);
    }
}
