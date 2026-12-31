//! The admin reads no `Value` by a key in brackets (issue #233): over the real tree, and on planted lines. Closest existing test:
//! `every_test_finds_its_folder_through_the_helper` in `manifest_reads.rs` is the same kind of source rule over another pattern, so
//! this file is its own (the pattern, the planted lines and the tree are different).

use headla_arch::json_key_reads::{key_reads, method_reads as key_reads_by_call, stale_documents};
use headla_arch::source_scan::admin_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn no_shipped_admin_code_reads_a_value_by_a_key() {
    assert_eq!(key_reads(&admin_sources()), Vec::<String>::new());
}

#[test]
fn an_index_by_text_is_found_and_a_list_written_out_is_not() {
    let found = key_reads(&[
        file(
            "admin/src/a.rs",
            "let a = v[\"id\"].as_i64();\nlet b = &body[ \"data\" ];\nlet c = f.control_options[\"min\"];\nlet d = x.get(0)[\"k\"];\n",
        ),
        file(
            "admin/src/b.rs",
            "let list = [\"a\", \"b\"];\nlet one = &[\"a\"];\nlet v = vec![\"a\"];\nmatch p { [\"roles\"] => 1, _ => 2 }\n// v[\"id\"]\nlet f = (Reach::All, [\"insert\"]);\n",
        ),
        file(
            "admin/src/c.rs",
            "fn shipped() {}\n#[cfg(test)]\nmod tests { fn t() { assert_eq!(v[\"id\"], 1); } }\n",
        ),
    ]);
    assert_eq!(
        found,
        [
            "admin/src/a.rs:1",
            "admin/src/a.rs:2",
            "admin/src/a.rs:3",
            "admin/src/a.rs:4"
        ]
    );
}

// Closest test: the one above, which plants lines for the pattern; this one plants the end of the shipped text.
#[test]
fn a_test_module_declared_in_another_file_does_not_end_the_scan() {
    let found = key_reads(&[file(
        "admin/src/d.rs",
        "#[cfg(test)]\npub mod source_blocks;\nlet a = v[\"id\"];\n#[cfg(test)]\n#[path = \"x.rs\"]\nmod tests;\nlet b = v[\"id\"];\n#[cfg(test)]\nmod tests {\n    let c = v[\"id\"];\n}\n",
    )]);
    assert_eq!(found, ["admin/src/d.rs:3", "admin/src/d.rs:7"]);
    // A test module with a visibility (`pub(super) mod tests {`) ends the shipped text as well.
    let scoped = key_reads(&[file(
        "admin/src/e.rs",
        "let a = v[\"id\"];\n#[cfg(test)]\npub(super) mod tests {\n    let b = v[\"id\"];\n}\n",
    )]);
    assert_eq!(scoped, ["admin/src/e.rs:1"]);
}

// Closest test: `an_index_by_text_is_found_and_a_list_written_out_is_not`, which plants lines for the brackets; this plants the calls.
#[test]
fn a_member_read_by_a_call_is_found_and_the_tree_holds_only_listed_ones() {
    let found = key_reads_by_call(&[
        file(
            "admin/src/a.rs",
            "let a = member(v, \"id\");\nlet b = v.get(\"id\");\nlet c = other_member(v);\nlet d = v.get(0);\n// v.get(\"x\")\n",
        ),
        file("admin/src/b.rs", "fn s() {}\n#[cfg(test)]\nmod tests { fn t() { v.get(\"id\"); } }\n"),
    ]);
    assert_eq!(found, ["admin/src/a.rs:1", "admin/src/a.rs:2"]);
    let tree = admin_sources();
    assert_eq!(key_reads_by_call(&tree), Vec::<String>::new());
    assert_eq!(stale_documents(&tree), Vec::<&str>::new());
}
