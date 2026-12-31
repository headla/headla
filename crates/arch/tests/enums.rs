//! No file brings back the `Control` and `Format` enums: controls and formats are registry entries.

use headla_arch::enums::{ids_matched_outside_the_registry, removed_enums};
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn control_and_format_variants_are_named_nowhere() {
    assert_eq!(removed_enums(&rust_sources()), Vec::<String>::new());
}

#[test]
fn planted_variants_are_found_and_longer_names_are_not() {
    let found = removed_enums(&[
        file(
            "crates/a/src/x.rs",
            "let c = Control::Text;\nlet f = Format::Badge;\n",
        ),
        file(
            "crates/a/src/y.rs",
            "// Control::Text in a comment\nlet p = CaptureScreenshotFormat::Png;\n",
        ),
        file(
            "crates/a/src/z.rs",
            "let l = LogFormat::Json;\nlet k = MyControl::A;\n",
        ),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/a/src/x.rs: Control::",
            "crates/a/src/x.rs: Format::"
        ]
    );
}

#[test]
fn the_admin_matches_no_control_or_format_id_outside_its_registry() {
    assert_eq!(
        ids_matched_outside_the_registry(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_planted_match_on_an_id_is_found_and_the_registry_is_exempt() {
    let found = ids_matched_outside_the_registry(&[
        file(
            "admin/src/pages/a.rs",
            "match f.control.as_str() {\n    \"text\" => 1,\n}\n",
        ),
        file(
            "admin/src/pages/b.rs",
            "if f.format == \"badge\" { }\nlet key = (f.control.as_str(), 1);\n",
        ),
        file(
            "admin/src/pages/c.rs",
            "// match f.control.as_str() in a comment\n",
        ),
        file(
            "admin/src/presentation/controls/mod.rs",
            "match f.control.as_str() { _ => 1 }\n",
        ),
        file(
            "crates/api/src/d.rs",
            "match f.control.as_str() { _ => 1 }\n",
        ),
    ]);
    assert_eq!(
        found,
        vec!["admin/src/pages/a.rs:1", "admin/src/pages/b.rs:1"]
    );
}

#[test]
fn a_field_type_is_named_only_in_its_modules_and_in_tests() {
    use headla_arch::enums::field_types_named_outside_the_type_folders as outside;
    assert_eq!(outside(&rust_sources()), Vec::<String>::new());
    let found = outside(&[
        file(
            "crates/core/src/model/types/integer.rs",
            "FieldType::Integer\n",
        ),
        file("crates/db/src/query/types/json.rs", "FieldType::Json\n"),
        file("crates/api/src/a.rs", "if t == FieldType::M2o {}\n"),
        file(
            "crates/api/src/b.rs",
            "// FieldType::M2o in a comment\nlet x = 1;\n",
        ),
        file(
            "crates/api/src/c.rs",
            "let a = 1;\n#[cfg(test)]\nmod t { fn f() { FieldType::Text; } }\n",
        ),
        file("crates/api/src/d_tests.rs", "FieldType::Text\n"),
        file("crates/db/tests/e.rs", "FieldType::Text\n"),
        file("crates/api/src/f.rs", "let k = MyFieldType::A;\n"),
        file(
            "crates/api/src/g.rs",
            "let k = FieldType::from_api(name);\n",
        ),
    ]);
    assert_eq!(found, vec!["crates/api/src/a.rs"]);
}

// Closest test: `a_field_type_is_named_only_in_its_modules_and_in_tests` above. It cannot be extended: key kinds have their own
// folders (and the ID types name their kind), so the places that may name them differ (issue #976).
#[test]
fn a_key_kind_is_named_only_in_its_modules_and_in_tests() {
    use headla_arch::enums::key_kinds_named_outside_their_modules as outside;
    assert_eq!(outside(&rust_sources()), Vec::<String>::new());
    let mut sources = vec![
        file("crates/core/src/model/key_kinds/uuid.rs", "KeyKind::Uuid\n"),
        file(
            "crates/db/src/query/key_kinds/number.rs",
            "KeyKind::Number\n",
        ),
        file(
            "crates/core/src/model/id_types/uuid7.rs",
            "key_kinds::uuid::kind()\n",
        ),
        file(
            "crates/db/src/a.rs",
            "match kind {\n    KeyKind::Number => \"bigserial\",\n}\n",
        ),
        file(
            "crates/api/src/b.rs",
            "if k == key_kinds::uuid::kind() {}\n",
        ),
        file(
            "crates/api/src/c.rs",
            "// KeyKind::Uuid in a comment\nlet k = key_kinds::shared();\nlet m = MyKeyKind::A;\n",
        ),
        file(
            "crates/api/src/d.rs",
            "let a = 1;\n#[cfg(test)]\nmod t { fn f() { KeyKind::Uuid; } }\n",
        ),
        file("crates/services/tests/e.rs", "KeyKind::Uuid\n"),
        file("crates/api/src/f.rs", "let k = KeyKind::named(id);\n"),
    ];
    sources.extend(kind_imports_and_ids());
    assert_eq!(
        outside(&sources),
        [
            "crates/db/src/a.rs",
            "crates/api/src/b.rs",
            "crates/api/src/g.rs",
            "crates/api/src/h.rs",
            "crates/api/src/i.rs",
            "crates/api/src/j.rs",
            "crates/api/src/k.rs",
            "crates/api/src/m.rs",
            "crates/api/src/n.rs",
            "crates/api/src/o.rs",
            "crates/core/src/model/id_types/mod.rs",
        ]
    );
}

/// Planted files for `a_key_kind_is_named_only_in_its_modules_and_in_tests` (review of #976, issue #1047): `g` to `k`, `m` to `o`
/// and the ID type registry pick out one kind, `l` does not.
fn kind_imports_and_ids() -> Vec<(String, String)> {
    vec![
        // A kind module brought in by a `use`, alone, in a group or all at once, then named bare (review of #976).
        file(
            "crates/api/src/g.rs",
            "use headla_core::model::key_kinds::uuid;\nif kind == uuid::kind() {}\n",
        ),
        file(
            "crates/api/src/h.rs",
            "use headla_core::model::key_kinds::{number, uuid};\n",
        ),
        file("crates/api/src/i.rs", "use headla_core::model::key_kinds::*;\n"),
        // The id of one kind compared or matched.
        file(
            "crates/api/src/j.rs",
            "match kind.id() {\n    \"uuid\" => 1,\n    _ => 0,\n}\n",
        ),
        file("crates/api/src/k.rs", "if kind.id() == \"number\" {}\n"),
        // Issue #1047: one kind looked up by its quoted id, and an id compared over several lines or the other way round.
        file(
            "crates/api/src/m.rs",
            "if kind == KeyKind::named(\"uuid\").unwrap_or_default() {}\n",
        ),
        file(
            "crates/api/src/n.rs",
            "if k.spec().id()\n    != \"uuid\"\n{}\n",
        ),
        file("crates/api/src/o.rs", "let same =\n    \"number\" == kind.id();\n"),
        // Issue #1047: only the per-type files of the ID types may name a kind, not the registry code in `id_types/mod.rs`.
        file(
            "crates/core/src/model/id_types/mod.rs",
            "match kind.id() {\n    \"uuid\" => 1,\n    _ => 0,\n}\n",
        ),
        // Not a kind: the registry module itself, other ids, a field type matched on its name, a comment.
        file(
            "crates/api/src/l.rs",
            "use headla_core::model::key_kinds::{self, shared};\nif r.id() == \"m2o\" {}\n\
             match c.id() {\n    \"user\" => 1,\n}\nmatch f.kind.as_str() {\n    \"uuid\" => 2,\n}\n\
             let k = KeyKind::named(name);\nlet t = FieldType::from_api(\"uuid\");\n\
             // if kind.id() == \"uuid\" {}\n",
        ),
    ]
}
