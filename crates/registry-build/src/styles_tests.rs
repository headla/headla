//! Tests of the stylesheet joiner on planted folders: the order, the two wrappers of the dark tokens, the comments
//! left out (text in quotes and escaped quotes kept, a comment never closed), a file that is missing and a file
//! that is not listed.

use super::{join, order};
use std::fs;
use std::path::PathBuf;

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("styles-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let path = dir.join(rel);
        assert!(fs::create_dir_all(path.parent().unwrap_or(&dir)).is_ok());
        assert!(fs::write(&path, text).is_ok(), "{rel}");
    }
    dir
}

const ORDER: &str = "# a comment\n\ntokens/light.css\ntokens/dark.css\nbase.css\nlater.css\n";

fn standard() -> Vec<(&'static str, &'static str)> {
    vec![
        ("order.txt", ORDER),
        ("tokens/light.css", "--a: #fff;\n--b: 1px;\n"),
        ("tokens/dark.css", "--a: #000;\n"),
        // A comment at the very start of a file leaves no space in front of the first rule, and one at the very end
        // leaves nothing behind.
        ("base.css", "/*first*/body { color: var(--a); }/*last*/\n"),
        (
            "later.css",
            concat!(
                "/* What x is for,\n   over two lines. */\n.x { margin: 0; } /* end */\n\n.y::before { content: \"/* kept */\"; }\n",
                // An escaped quote does not end the text in quotes, and the comment after the closed quote is dropped.
                ".z::before { content: \"\\\"/* kept */\\\"\"; } /* gone */\n",
                // A comment separates tokens: between two non-space characters it leaves one space.
                ".u { margin: 1px/*x*/2px; grid-area: a/**/b; }\n",
                // A slash or a star on its own is not a comment.
                ".s { font: 12px/1.5 a; width: calc(2 * 3px); }\n",
                // A quote that holds more than one character before a comment-like text stays open until its own quote.
                ".q::before { content: \"a/* kept */\"; }\n",
                // A slash inside a comment does not end it; only a star followed by a slash does.
                ".t { a: b; } /* a/b */\n",
                // Two comments next to each other leave one space; a comment after a space leaves none.
                ".c { margin: 1px/*a*//*b*/2px; padding: 1px /*x*/2px; }\n",
                // A comment that is never closed drops the rest of the file.
                ".w { a: b; } /* never closed\n.v { gone: yes; }\n",
            ),
        ),
    ]
}

#[test]
fn the_order_skips_comments_and_blank_lines() {
    assert_eq!(
        order(ORDER),
        [
            "tokens/light.css",
            "tokens/dark.css",
            "base.css",
            "later.css"
        ]
    );
}

#[test]
fn the_files_are_joined_in_order_and_the_tokens_are_wrapped_for_the_themes() {
    let dir = folder("join", &standard());
    let css = join(&dir).unwrap_or_default();
    let at = |needle: &str| css.find(needle).unwrap_or(usize::MAX);
    assert!(
        css.contains(":root {\n  --a: #fff;\n  --b: 1px;\n}\n"),
        "{css}"
    );
    assert!(
        css.contains(":root[data-theme=\"dark\"] {\n  --a: #000;\n}\n"),
        "{css}"
    );
    assert!(
        css.contains("@media (prefers-color-scheme: dark) {\n  :root:not([data-theme=\"light\"]) {\n    --a: #000;\n  }\n}\n"),
        "{css}"
    );
    assert!(
        at(":root {") < at(":root[data-theme")
            && at(":root[data-theme") < at("body {")
            && at("body {") < at(".x {")
    );
    assert_eq!(
        css.matches("--a: #000;").count(),
        2,
        "written once, used twice"
    );
    // The comments are for the people who edit admin/styles; the served file leaves them out (issue #451: they were half of
    // its size), but text in quotes that looks like a comment is kept.
    assert!(
        !css.contains("What x is for") && !css.contains("end */"),
        "{css}"
    );
    assert!(
        css.contains(".x { margin: 0; }\n.y::before { content: \"/* kept */\"; }\n"),
        "{css}"
    );
    assert!(
        css.contains(concat!(
            "\n.z::before { content: \"\\\"/* kept */\\\"\"; }\n.u { margin: 1px 2px; grid-area: a b; }\n",
            ".s { font: 12px/1.5 a; width: calc(2 * 3px); }\n.q::before { content: \"a/* kept */\"; }\n",
            ".t { a: b; }\n.c { margin: 1px 2px; padding: 1px 2px; }\n.w { a: b; }\n"
        )),
        "{css}"
    );
    assert!(css.contains("}\nbody { color: var(--a); }\n.x {"), "{css}");
    assert!(
        !css.contains("gone") && !css.contains("never closed"),
        "{css}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_file_and_an_unlisted_file_are_errors() {
    let mut files = standard();
    files.retain(|(n, _)| *n != "later.css");
    let dir = folder("missing", &files);
    assert!(join(&dir).unwrap_err().contains("later.css"));
    let _ = fs::remove_dir_all(&dir);
    let mut files = standard();
    files.push(("extra/new.css", "a { b: c; }\n"));
    let dir = folder("unlisted", &files);
    assert_eq!(
        join(&dir),
        Err("not in order.txt: extra/new.css".to_string())
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Issue #297: a line `<folder>/*` takes every file of that folder that no other line names, in name order, at the place
/// of the line; so a new stylesheet in such a folder edits no list. A file the list names keeps its own place and is not
/// joined twice; a folder line for a folder that is not there is an error.
#[test]
fn a_folder_line_joins_the_unnamed_files_of_its_folder_in_name_order_at_its_place() {
    let mut files = standard();
    let order =
        "tokens/light.css\ntokens/dark.css\nextra/named.css\nbase.css\nextra/*\nlater.css\n";
    files[0] = ("order.txt", order);
    files.push(("extra/named.css", ".named { a: b; }\n"));
    files.push(("extra/b.css", ".bee { a: b; }\n"));
    files.push(("extra/a.css", ".ay { a: b; }\n"));
    files.push(("extra/deep/c.css", ".cee { a: b; }\n"));
    let dir = folder("wildcard", &files);
    let css = join(&dir).unwrap_or_else(|e| format!("ERROR {e}"));
    let at = |needle: &str| css.find(needle).unwrap_or(usize::MAX);
    assert!(!css.starts_with("ERROR"), "{css}");
    assert!(
        at(".named") < at("body {")
            && at("body {") < at(".ay")
            && at(".ay") < at(".bee")
            && at(".bee") < at(".cee")
            && at(".cee") < at(".x {"),
        "{css}"
    );
    assert_eq!(css.matches(".named").count(), 1, "{css}");
    let _ = fs::remove_dir_all(&dir);
    let mut files = standard();
    files[0] = (
        "order.txt",
        "tokens/light.css\ntokens/dark.css\nbase.css\nlater.css\nnone/*\n",
    );
    let dir = folder("wildcard-missing", &files);
    assert!(join(&dir).unwrap_err().contains("none"));
    let _ = fs::remove_dir_all(&dir);
}
