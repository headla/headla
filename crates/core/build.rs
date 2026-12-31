//! Generates the lists of the registries of `headla-core` from their folders: every file in
//! `src/presentation/controls`, `src/presentation/formats`, `src/model/types`, `src/model/relations`, `src/model/id_types`, `src/model/key_kinds`, `src/settings/sections`, `src/items/filter/operators`, `src/items/filter/variables` and `src/items/counts` is an entry,
//! and every `locales/<tag>.ftl` is a language of the server's own words (issue #239).

use headla_registry_build::{locales, run, Folder};

/// The registry folders of `headla-core` (issue #1052): a new folder is one more row here, so `main` stays short.
const FOLDERS: &[Folder<'static>] = &[
    Folder {
        name: "controls",
        dir: "src/presentation/controls",
        entry_trait: "crate::presentation::ControlSpec",
        rules_trait: Some("crate::presentation::ControlRules"),
    },
    Folder {
        name: "formats",
        dir: "src/presentation/formats",
        entry_trait: "crate::presentation::FormatSpec",
        rules_trait: Some("crate::presentation::FormatRules"),
    },
    Folder {
        name: "sections",
        dir: "src/settings/sections",
        entry_trait: "crate::settings::SettingsSection",
        rules_trait: None,
    },
    Folder {
        name: "recipes",
        dir: "src/model/recipes",
        entry_trait: "crate::model::recipes::Recipe",
        rules_trait: None,
    },
    Folder {
        name: "relations",
        dir: "src/model/relations",
        entry_trait: "crate::model::relations::RelationKind",
        rules_trait: None,
    },
    Folder {
        name: "id_types",
        dir: "src/model/id_types",
        entry_trait: "crate::model::id_types::IdTypeSpec",
        rules_trait: None,
    },
    Folder {
        name: "key_kinds",
        dir: "src/model/key_kinds",
        entry_trait: "crate::model::key_kinds::KeyKindSpec",
        rules_trait: None,
    },
    Folder {
        name: "types",
        dir: "src/model/types",
        entry_trait: "crate::model::types::TypeSpec",
        rules_trait: None,
    },
    Folder {
        name: "expr_functions",
        dir: "src/items/expr/functions",
        entry_trait: "crate::items::expr::ExprFunction",
        rules_trait: None,
    },
    Folder {
        name: "rule_actions",
        dir: "src/items/rules/actions",
        entry_trait: "crate::items::rules::RuleAction",
        rules_trait: None,
    },
    Folder {
        name: "counts",
        dir: "src/items/counts",
        entry_trait: "crate::items::counts::CountSpec",
        rules_trait: None,
    },
    Folder {
        name: "operators",
        dir: "src/items/filter/operators",
        entry_trait: "crate::items::filter::OperatorSpec",
        rules_trait: None,
    },
    Folder {
        name: "variables",
        dir: "src/items/filter/variables",
        entry_trait: "crate::items::filter::variables::VariableSpec",
        rules_trait: None,
    },
];

fn main() {
    run(FOLDERS);
    locales::run("locales");
}
