//! Generates the lists of the registries of the admin from their folders: every module in
//! `src/presentation/controls` and `src/presentation/formats` is an entry (the views of a control and
//! of a format; their descriptions and rules are in `headla-core`), every page of
//! `src/app/shell/nav` (the entries of the sidebar and of the Settings hub), every module
//! in `src/app/shell/aside/panels` (a view of the right panel), and every module in
//! `src/features/model/id_types` (the name and help of an ID type).

use headla_registry_build::{locales, run, Folder};

fn main() {
    run(&[
        Folder {
            name: "controls",
            dir: "src/presentation/controls",
            entry_trait: "crate::presentation::ControlView",
            rules_trait: None,
        },
        Folder {
            name: "formats",
            dir: "src/presentation/formats",
            entry_trait: "crate::presentation::FormatView",
            rules_trait: None,
        },
        Folder {
            name: "signin_methods",
            dir: "src/features/auth/methods",
            entry_trait: "crate::features::auth::methods::SignInView",
            rules_trait: None,
        },
        Folder {
            name: "panels",
            dir: "src/app/shell/aside/panels",
            entry_trait: "crate::app::shell::aside::panels::PanelView",
            rules_trait: None,
        },
        Folder {
            name: "relations",
            dir: "src/presentation/relations",
            entry_trait: "crate::presentation::RelationView",
            rules_trait: None,
        },
        Folder {
            name: "id_types",
            dir: "src/features/model/id_types",
            entry_trait: "crate::features::model::id_types::IdTypeView",
            rules_trait: None,
        },
        Folder {
            name: "nav",
            dir: "src/app/shell/nav",
            entry_trait: "crate::app::shell::nav::NavPage",
            rules_trait: None,
        },
    ]);
    locales::run("locales");
}
