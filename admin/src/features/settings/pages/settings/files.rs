//! The setting of the files: whether a photo that is uploaded keeps what its camera wrote beside the picture (issue #1515). The server takes the data
//! out; this only edits the setting.

use super::draft::Draft;
use super::section::Setting;
use crate::components::Checkbox;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::settings::Settings;

/// The setting when it changed; only when the person may read it (the saved settings hold it).
pub fn changes(saved: &Settings, keep: bool) -> Settings {
    Settings {
        keep_camera_data: saved
            .keep_camera_data
            .filter(|now| *now != keep)
            .map(|_| keep),
        ..Settings::default()
    }
}

/// The id of the help text, which the box names as its description.
const HELP: &str = "camera-data-help";

/// The switch for the camera data of photos.
#[component]
pub fn FileFields(draft: Signal<Draft>) -> Element {
    let mut draft = draft;
    let checked = draft.read().camera;
    rsx! {
        Setting { key_name: "keep_camera_data",
            Checkbox {
                label: t!("settings-files-camera"),
                checked, testid: "camera-data-input", describedby: HELP, onchange: move |on: bool| draft.write().camera = on,
            }
            div { class: "description", id: HELP, {t!("settings-files-camera-help")} }
        }
    }
}
