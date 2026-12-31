//! The duplication rule (issue #503): a block of at least 50 tokens on at least 6 lines that hold its tokens (issue #611),
//! appearing more than once in the Rust crates, the admin, its styles or the scripts of both, is a copy. Each case is shown
//! on planted source, then the rule runs over the real tree with its baseline, which can only go down. How the finder picks
//! its copies is in `duplication_finder.rs`, the cases of the baseline in `duplication_baseline.rs`.
//!
//! A new test file: the closest test is `hardcoded_text.rs` (planted source, then the real tree with a baseline), but it holds
//! the cases of another rule, so this rule gets its own file the same way.

use headla_arch::baseline;
use headla_arch::duplication::{check, entries, excluded, find, sources, total_lines};

mod duplication_common;

use duplication_common::{file, found, BLOCK};

#[test]
fn a_block_copied_into_another_file_is_found_with_its_lines() {
    let a = format!("//! A.\nfn a() {{}}\n{BLOCK}");
    let b = format!("//! B.\n\n\nstruct B;\n{BLOCK}fn b() {{}}\n");
    let all = found(&[file("crates/x/src/a.rs", &a), file("admin/src/y/b.rs", &b)]);
    assert_eq!(all.len(), 1, "{all:?}");
    let d = &all[0];
    assert_eq!(
        (d.first.path.as_str(), d.first.from, d.first.to),
        ("crates/x/src/a.rs", 3, 12)
    );
    assert_eq!(
        (d.copy.path.as_str(), d.copy.from, d.copy.to),
        ("admin/src/y/b.rs", 5, 14)
    );
    // One entry for each file that holds the block, with the same fingerprint.
    let entry = entries(&all);
    let block = |e: &str| e.rsplit(' ').next().map(String::from);
    assert_eq!(entry.len(), 2, "{entry:?}");
    assert!(
        entry[0].starts_with("admin/src/y/b.rs: block "),
        "{entry:?}"
    );
    assert!(
        entry[1].starts_with("crates/x/src/a.rs: block "),
        "{entry:?}"
    );
    assert_eq!(block(&entry[0]), block(&entry[1]));
    assert_eq!(total_lines(&all), 10);
}

#[test]
fn white_space_and_comments_do_not_hide_a_copy() {
    let reformatted = BLOCK
        .replace("    ", "\t\t")
        .replace(";\n", "; // note\n/* more */\n");
    let all = found(&[file("a.rs", BLOCK), file("b.rs", &reformatted)]);
    assert_eq!(all.len(), 1, "{all:?}");
}

#[test]
fn a_copy_inside_one_file_is_found() {
    let all = found(&[file("a.rs", &format!("{BLOCK}\nfn gap() {{}}\n{BLOCK}"))]);
    assert_eq!(all.len(), 1, "{all:?}");
    let entry = entries(&all);
    assert_eq!(entry.len(), 1, "{entry:?}");
    assert!(
        entry[0].starts_with("a.rs: block ") && entry[0].ends_with(", 2 times"),
        "{entry:?}"
    );
    assert_eq!(total_lines(&all), 10);
    // A run of one repeated word: the copy starts only where the first appearance ends, never over its own tokens.
    let run = found(&[file("r.rs", &"word\n".repeat(120))]);
    assert_eq!(run.len(), 1, "{run:?}");
    assert_eq!((run[0].first.from, run[0].first.to), (1, 50), "{run:?}");
    assert_eq!((run[0].copy.from, run[0].copy.to), (51, 100), "{run:?}");
}

#[test]
fn a_short_block_or_one_on_few_lines_is_not_a_copy() {
    let short = "fn a(x: u8) -> u8 {\n    let y = x + 1;\n    y * 2\n}\n";
    assert!(found(&[file("a.rs", short), file("b.rs", short)]).is_empty());
    let one_line = BLOCK.replace('\n', " ");
    assert!(found(&[file("a.rs", &one_line), file("b.rs", &one_line)]).is_empty());
}

// A new test, named in issue #611: the closest is `white_space_and_comments_do_not_hide_a_copy`, which checks that a copy is
// still found; this one checks its size, which must not move when only a comment or a blank line moves.
#[test]
fn a_comment_inside_a_copy_does_not_change_its_lines() {
    let plain = found(&[file("a.rs", BLOCK), file("b.rs", BLOCK)]);
    let noted = BLOCK.replacen(";\n", ";\n    // a note\n\n", 1);
    let with = found(&[file("a.rs", &noted), file("b.rs", &noted)]);
    assert_eq!((plain.len(), with.len()), (1, 1), "{plain:?} {with:?}");
    assert_eq!(total_lines(&with), total_lines(&plain));
    assert_eq!(total_lines(&with), 10);
    // A text literal written over two lines holds code on both: the second line counts.
    let wrapped = BLOCK.replace("{label}{}", "{label}\n{}");
    let long = found(&[file("a.rs", &wrapped), file("b.rs", &wrapped)]);
    assert_eq!(total_lines(&long), 11, "{long:?}");
    // A line inside a literal that holds no other token counts too: the literal ends below its first line.
    let tall = BLOCK.replace("{label}{}", "{label}\n\n{}");
    let tall = found(&[file("a.rs", &tall), file("b.rs", &tall)]);
    assert_eq!(total_lines(&tall), 12, "{tall:?}");
}

// A new test, named in issue #611: the closest is `a_short_block_or_one_on_few_lines_is_not_a_copy`, which puts the block on
// one line; this one keeps the span at 6 lines with comments, which must not count towards the fewest lines.
#[test]
fn a_block_on_fewer_than_six_code_lines_is_no_copy() {
    let code: Vec<&str> = BLOCK.lines().collect();
    let squeezed = format!(
        "{}\n// one\n// two\n{}\n// three\n{}\n",
        code[..3].join(" "),
        code[3..6].join(" "),
        code[6..].join(" ")
    );
    assert!(found(&[file("a.rs", &squeezed), file("b.rs", &squeezed)]).is_empty());
}

#[test]
fn a_block_that_differs_in_one_name_is_not_a_copy_of_the_whole() {
    let renamed = BLOCK.replace("label", "title");
    assert!(found(&[file("a.rs", BLOCK), file("b.rs", &renamed)]).is_empty());
}

#[test]
fn a_copy_in_the_styles_is_found() {
    let css: String = (0..8)
        .map(|i| {
            format!(".card-{i} {{ padding: var(--space-{i}); border: 1px solid var(--line); }}\n")
        })
        .collect();
    let all = found(&[
        file("admin/styles/a.css", &css),
        file("admin/styles/b.css", &css),
    ]);
    let entry = entries(&all);
    assert!(
        entry[0].starts_with("admin/styles/a.css: block "),
        "{entry:?}"
    );
    assert!(
        entry[1].starts_with("admin/styles/b.css: block "),
        "{entry:?}"
    );
    assert_eq!(total_lines(&all), 8);
    // CSS comments do not nest: a `/*` inside one does not hide the rest of the stylesheet.
    let commented = format!("/* old: /* card */\n{css}");
    let all = found(&[
        file("admin/styles/a.css", &commented),
        file("admin/styles/b.css", &css),
    ]);
    assert_eq!(all.len(), 1, "{all:?}");
}

#[test]
fn a_copy_in_the_admin_scripts_is_found_with_their_line_comments_left_out() {
    let commented = BLOCK.replace(";\n", "; // note\n");
    let all = found(&[
        file("admin/assets/a.js", BLOCK),
        file("admin/assets/b.js", &commented),
    ]);
    assert_eq!(all.len(), 1, "{all:?}");
    // A `//` or `/*` inside a template literal or a regular expression is text, not a comment: a name that differs after
    // it on the line still splits the block, and the rest of the file is still read.
    let with = |x: &str, name: &str| {
        let line = format!("{x} + row.{name}.trim()");
        file(
            "admin/assets/a.js",
            &BLOCK.replace("row.label.trim()", &line),
        )
    };
    for x in ["`https://x`", "/x:\\/\\//", "/[/*]/"] {
        let (a, b) = (with(x, "label"), with(x, "title"));
        let split = found(&[a.clone(), ("admin/assets/b.js".into(), b.1)]);
        assert!(split.is_empty(), "{x}: {split:?}");
        let whole = found(&[a.clone(), ("admin/assets/b.js".into(), a.1)]);
        assert_eq!(whole.len(), 1, "{x}: {whole:?}");
    }
}

#[test]
fn every_excluded_path_has_a_reason_and_exists() {
    let list = excluded::list().unwrap_or_else(|e| panic!("{e}"));
    assert!(!list.is_empty());
    for bad in [
        "crates/x/tests/\n",
        "crates/x/tests/  # \n",
        "crates/x/tests  # a folder without its `/`\n",
        "/crates/x/a.rs  # absolute\n",
        "crates/../x/a.rs  # climbs\n",
        "crates/x/*.rs  # a pattern\n",
    ] {
        assert!(excluded::parse(bad).is_err(), "refused: {bad}");
    }
    let root = headla_arch::source_scan::root();
    for (path, _) in &list {
        let at = root.join(path);
        let kind = if path.ends_with('/') {
            at.is_dir()
        } else {
            at.is_file()
        };
        assert!(kind, "excluded path does not exist as written: {path}");
    }
}

#[test]
fn a_file_entry_covers_only_that_file_and_a_folder_entry_only_what_is_inside() {
    assert!(excluded::covers("crates/x/a.rs", "crates/x/a.rs"));
    assert!(!excluded::covers("crates/x/a.rs", "crates/x/a.rs.bak"));
    assert!(excluded::covers("crates/x/tests/", "crates/x/tests/a.rs"));
    assert!(!excluded::covers(
        "crates/x/tests/",
        "crates/x/tests_util/a.rs"
    ));
}

#[test]
fn the_scanned_sources_are_the_crates_the_admin_its_styles_and_scripts_without_the_excluded() {
    let all = sources().unwrap_or_else(|e| panic!("{e}"));
    let list = excluded::list().unwrap_or_else(|e| panic!("{e}"));
    let has = |pre: &str, ext: &str| {
        all.iter()
            .any(|(p, _)| p.starts_with(pre) && p.ends_with(ext))
    };
    assert!(has("crates/", ".rs") && has("admin/src/", ".rs") && has("admin/", ".css"));
    assert!(has("admin/assets/boot.js", ".js") && has("admin/assets/theme-init.js", ".js"));
    for (p, _) in &all {
        assert!(
            !list.iter().any(|(x, _)| excluded::covers(x, p)),
            "{p} is excluded"
        );
    }
}

#[test]
fn the_tree_has_no_copy_beyond_its_baseline() {
    let all = find(&sources().unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}"));
    eprintln!(
        "duplication: {} copies, {} duplicated lines",
        all.len(),
        total_lines(&all)
    );
    let text =
        std::fs::read_to_string(baseline::path("duplication")).unwrap_or_else(|e| panic!("{e}"));
    if let Err(e) = check(&all, &text) {
        panic!("{e}");
    }
    // One extra line that matches no copy (as a union merge can bring back, issue #825) fails, naming the line.
    let stale = "crates/x/src/gone.rs: block 00000000";
    let err = check(&all, &format!("{stale}\n{text}")).unwrap_err();
    assert!(
        err.contains(&format!("stale baseline entry: {stale}; remove it")),
        "{err}"
    );
}

/// A new test, named in issue #614: the closest is
/// `the_scanned_sources_are_the_crates_the_admin_its_styles_and_scripts_without_the_excluded`, which checks the kinds of file
/// per folder; this one names the self-test's scripts and the vendored file one by one, as the issue lists them, so the
/// review finds it by its name and a later change to the kinds above cannot drop these files unseen.
#[test]
fn the_scripts_of_the_crates_are_read() {
    let all = sources().unwrap_or_else(|e| panic!("{e}"));
    let has = |path: &str| all.iter().any(|(p, _)| p == path);
    assert!(has("crates/check/src/steps/ui/nav_look.js"));
    assert!(has("crates/check/look/review-403/run.mjs"));
    assert!(!has("crates/check/vendor/axe-core/axe.min.js"));
}
