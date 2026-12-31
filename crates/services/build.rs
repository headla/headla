//! Generates the lists of the registries of `headla-services` from their folders: every file in
//! `src/activity/export/sinks` (the sinks of the log export), `src/auth/methods` (the sign-in methods),
//! `src/auth/factors` (the second factors), `src/files/drivers` (the storage drivers), `src/files/codecs` (the picture formats of a
//! transform, issue #287), `src/automations/actions` (the actions) and `src/items/export/formats` (the formats of an item export) is
//! an entry.

use headla_registry_build::{run, Folder};

fn main() {
    run(&[
        Folder {
            name: "sinks",
            dir: "src/activity/export/sinks",
            entry_trait: "crate::activity::export::SinkKind",
            rules_trait: None,
        },
        Folder {
            name: "methods",
            dir: "src/auth/methods",
            entry_trait: "crate::auth::methods::AuthMethod",
            rules_trait: None,
        },
        Folder {
            name: "factors",
            dir: "src/auth/factors",
            entry_trait: "crate::auth::factors::SecondFactor",
            rules_trait: None,
        },
        Folder {
            name: "drivers",
            dir: "src/files/drivers",
            entry_trait: "crate::files::drivers::DriverKind",
            rules_trait: None,
        },
        Folder {
            name: "export_formats",
            dir: "src/items/export/formats",
            entry_trait: "crate::items::export::formats::ExportFormat",
            rules_trait: None,
        },
        Folder {
            name: "picture_codecs",
            dir: "src/files/codecs",
            entry_trait: "crate::files::codecs::PictureCodec",
            rules_trait: None,
        },
        Folder {
            name: "actions",
            dir: "src/automations/actions",
            entry_trait: "crate::automations::actions::Action",
            rules_trait: None,
        },
    ]);
}
