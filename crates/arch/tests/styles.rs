//! Style rules over the real tree: every style file is in the order list and the stylesheet joins, no style
//! file outside the tokens writes a colour, and the Rust of the admin writes none in code except the files of the colours people
//! choose. Each rule is shown on planted text too.

use headla_arch::source_scan::{files, rust_sources};
use headla_arch::styles::{colours_in_admin_code, colours_outside_the_tokens, has_colour};
use headla_registry_build::styles::{join, DARK, LIGHT};

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_style_file_is_listed_and_the_stylesheet_joins() {
    let dir = headla_arch::source_scan::root().join("admin/styles");
    let css = join(&dir).unwrap_or_else(|e| format!("ERROR {e}"));
    assert!(!css.starts_with("ERROR"), "{css}");
    assert!(css.contains(":root {") && css.contains(":root[data-theme=\"dark\"] {"));
    assert!(css.contains(":root:not([data-theme=\"light\"])"));
    assert_eq!((LIGHT, DARK), ("tokens/light.css", "tokens/dark.css"));
    // Issue #297: a new stylesheet of a component or a feature joins at its folder line, so it edits no list.
    let order = std::fs::read_to_string(dir.join("order.txt")).unwrap_or_default();
    let lines = headla_registry_build::styles::order(&order);
    for folder in ["components/*", "features/*"] {
        assert!(
            lines.iter().any(|l| l == folder),
            "order.txt has no line {folder}"
        );
    }
}

#[test]
fn no_colour_is_written_outside_the_token_files() {
    let styles = files("admin/styles", &["css"]);
    assert!(styles.len() >= 30, "{} style files", styles.len());
    assert_eq!(colours_outside_the_tokens(&styles), Vec::<String>::new());
}

#[test]
fn the_rust_of_the_admin_writes_no_colour_in_code_except_the_colours_people_choose() {
    let found = colours_in_admin_code(&rust_sources());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_planted_colour_is_found_outside_the_choices() {
    let file = |p: &str| (p.to_string(), "let c = \"#0e9f8e\";\n".to_string());
    let found = colours_in_admin_code(&[
        file("admin/src/components/inputs/color_input/parse.rs"),
        file("admin/src/pages/home.rs"),
    ]);
    assert_eq!(found, vec!["admin/src/pages/home.rs"]);
}

#[test]
fn colours_are_found_in_every_notation_and_words_are_not_colours() {
    for yes in [
        "color: #fff;",
        "a { b: #0E9F8E }",
        "x: rgba(0, 0, 0, .2)",
        "stroke='%23868e96'",
        "hsl(10 20% 30%)",
        "#abcd",
    ] {
        assert!(has_colour(yes), "{yes}");
    }
    for no in [
        "issue #12",
        "#[derive(Debug)]",
        "color: var(--gray-6);",
        "id=\"#main-content\"",
        "a#b",
        "#deadbeefs",
    ] {
        assert!(!has_colour(no), "{no}");
    }
}

#[test]
fn planted_colours_outside_the_tokens_are_found() {
    let styles = [
        pair("admin/styles/tokens/light.css", "--a: #fff;\n"),
        pair("admin/styles/components/x.css", ".x { color: var(--a); }\n"),
        pair(
            "admin/styles/components/y.css",
            ".y { background: rgba(0,0,0,.5); }\n",
        ),
        pair(
            "admin/styles/features/z.css",
            "/* #fff is the token */\n.z { margin: 0; }\n",
        ),
        // Issue numbers in comments (issue #399): on the line of a rule, and across lines, they are not colours.
        pair(
            "admin/styles/components/w.css",
            ".w { margin: 0; } /* see #250 */\n/* a comment\n   over lines, as in #246 */\n.w2 { top: 0; }\n",
        ),
        // A real colour outside a comment fails, even on a line that also has a comment with an issue number.
        pair(
            "admin/styles/components/q.css",
            ".q { color: #250; } /* see #246 */\n",
        ),
        // A `/*` inside a string or an unquoted `url(...)` starts no comment (issue #426): the colour after it fails.
        pair(
            "admin/styles/components/s.css",
            ".s::before { content: \"/*\"; color: #f00; }\n",
        ),
        pair(
            "admin/styles/components/u.css",
            ".u { background: url(a/*b.png); color: #f00; } /* */\n",
        ),
    ];
    assert_eq!(
        colours_outside_the_tokens(&styles),
        vec![
            "admin/styles/components/y.css",
            "admin/styles/components/q.css",
            "admin/styles/components/s.css",
            "admin/styles/components/u.css"
        ]
    );
    let code = [
        pair("admin/src/a.rs", "let c = \"#0e9f8e\";\n"),
        pair(
            "admin/src/b.rs",
            "// the colour #0e9f8e is a token\nlet n = 1;\n",
        ),
        pair("admin/src/c_tests.rs", "let c = \"#0e9f8e\";\n"),
        pair(
            "admin/src/e.rs",
            "let n = 1;\n#[cfg(test)]\nlet c = \"#0e9f8e\";\n",
        ),
        pair("crates/api/src/d.rs", "let c = \"#0e9f8e\";\n"),
        // Issue numbers in Rust comments of every form are not colours (issue #426).
        pair(
            "admin/src/f.rs",
            "foo(); /* see #250 */\nfoo();// #250\n/* over\n   lines, #246 */\n",
        ),
        // A `//` or `/*` inside a string or a character starts no comment: the colour after it still fails.
        pair(
            "admin/src/g.rs",
            "let u = \"https://x\"; let c = \"#0e9f8e\";\n",
        ),
        pair("admin/src/h.rs", "let q = '\"'; let c = \"/* #0e9f8e\";\n"),
    ];
    assert_eq!(
        colours_in_admin_code(&code),
        vec!["admin/src/a.rs", "admin/src/g.rs", "admin/src/h.rs"]
    );
}

/// Issue #268: the admin's font is the person's system font with Inter after it, and Arabic has a bundled fallback that
/// loads only for its language. These read the same style files as the tests above (the closest test is
/// `every_style_file_is_listed_and_the_stylesheet_joins`, which is about the join; a rule about one stack needs its own test).
fn read(path: &str) -> String {
    std::fs::read_to_string(headla_arch::source_scan::root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The one font stack of the admin: no generic `system-ui` before Inter, so a system without the named fonts gets Inter.
const SYSTEM_STACK: &str = r#"-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Inter", "Inter Fallback", sans-serif"#;

#[test]
fn the_admin_font_is_the_system_font_with_inter_after_it() {
    let base = read("admin/styles/base/base.css");
    assert!(
        base.contains(&format!(
            "body {{\n  font-family: {SYSTEM_STACK};\n  font-size: 0.9375rem;"
        )),
        "body keeps the system stack at 15 px (0.9375 rem of the 16 px root)"
    );
    let styles = files("admin/styles", &["css"]);
    let stylistic: Vec<&str> = styles
        .iter()
        .filter(|(_, css)| css.contains("cv11") || css.contains("ss01"))
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(
        stylistic,
        Vec::<&str>::new(),
        "Inter's cv11 and ss01 are off"
    );
}

#[test]
fn arabic_has_a_bundled_fallback_for_its_language_only() {
    let base = read("admin/styles/base/base.css");
    let fonts = read("admin/styles/base/fonts.css");
    let (family, file) = ("Noto Sans Arabic", "NotoSansArabic-subset.woff2");
    assert!(
        base.contains("body:lang(ar) {") && base.contains(&format!("\"{family}\", sans-serif")),
        "the body stack of Arabic names {family} after the system fonts"
    );
    assert!(
        fonts.contains(&format!("font-family: \"{family}\";"))
            && fonts.contains(file)
            && fonts.contains("unicode-range:"),
        "{family} is declared with its file and a unicode-range, so it loads only for its script"
    );
    assert!(
        !SYSTEM_STACK.contains("Noto"),
        "English has no Noto font in its stack"
    );
    assert!(read("NOTICE").contains(family), "NOTICE names the font");
    for bundled in [file, "OFL-Noto.txt"] {
        assert!(
            headla_arch::source_scan::root()
                .join("admin/assets/fonts")
                .join(bundled)
                .is_file(),
            "{bundled} is bundled: the font and the SIL licence of Noto"
        );
    }
}

#[test]
fn inter_is_not_preloaded_so_it_loads_only_when_the_system_font_lacks_a_glyph() {
    let html = read("admin/assets/index.html");
    assert!(
        !html.contains("as=\"font\""),
        "no font is preloaded by the page"
    );
}

/// Every `{` closes once and no `}` comes before its `{` (a stray `}` at the top level makes the browser read the next rule as its
/// prelude and drop it: the editing area of the rich text control lost its border this way). Comments are left out.
fn braces_balanced(css: &str) -> bool {
    let mut depth: i64 = 0;
    let mut rest = css.to_string();
    while let Some(start) = rest.find("/*") {
        let end = rest[start..]
            .find("*/")
            .map_or(rest.len(), |e| start + e + 2);
        rest.replace_range(start..end, "");
    }
    for c in rest.chars() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

#[test]
fn every_style_file_has_balanced_braces() {
    let styles = files("admin/styles", &["css"]);
    let bad: Vec<String> = styles
        .iter()
        .filter(|(_, text)| !braces_balanced(text))
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(bad, Vec::<String>::new());
}

#[test]
fn a_planted_stray_brace_is_found() {
    assert!(braces_balanced(".a { color: red; } /* } */ .b { top: 0; }"));
    assert!(!braces_balanced(".a { top: 0; } } .b { top: 1; }"));
    assert!(!braces_balanced(".a { top: 0; "));
}
