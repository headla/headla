//! Build script of the database crate: the migrations are embedded by `sqlx::migrate!`, so the crate is built
//! again when they change; and the lists of the SQL operators, the SQL variables, the SQL field types, the kinds of key and the relation kinds are generated from their folders
//! (every file in `src/query/operators`, `src/query/variables`, `src/query/types`, `src/query/key_kinds`, `src/repositories/model/relations` and `src/repositories/items/counts` is an entry).

use headla_registry_build::{run, Folder};

fn main() {
    // The migrations are embedded by `sqlx::migrate!`; rebuild when they change.
    println!("cargo:rerun-if-changed=../../migrations");
    run(&[
        Folder {
            name: "operators",
            dir: "src/query/operators",
            entry_trait: "crate::query::operator::OperatorSql",
            rules_trait: None,
        },
        Folder {
            name: "variables",
            dir: "src/query/variables",
            entry_trait: "crate::query::variables::VariableSql",
            rules_trait: None,
        },
        Folder {
            name: "key_kinds",
            dir: "src/query/key_kinds",
            entry_trait: "crate::query::key_kinds::KeyKindSql",
            rules_trait: None,
        },
        Folder {
            name: "relations",
            dir: "src/repositories/model/relations",
            entry_trait: "crate::repositories::model::relations::RelationSql",
            rules_trait: None,
        },
        Folder {
            name: "counts",
            dir: "src/repositories/items/counts",
            entry_trait: "crate::repositories::items::counts::CountSql",
            rules_trait: None,
        },
        Folder {
            name: "types",
            dir: "src/query/types",
            entry_trait: "crate::query::types::TypeSql",
            rules_trait: None,
        },
    ]);
}
