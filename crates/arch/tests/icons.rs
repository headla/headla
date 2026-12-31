//! One icon system: no hand-drawn icons, and every icon name used is in the pinned Lucide set.

use headla_arch::icon_calls::with_one_icon_call;
use headla_arch::pinned_icons::{
    hand_drawn_icon_files, icon_names, names_not_in_the_set, svg_outside_the_icon_components,
};
use headla_arch::source_scan::{root, rust_sources};
use std::collections::BTreeSet;
use std::fs;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

fn pinned() -> BTreeSet<String> {
    let text =
        fs::read_to_string(root().join("admin/assets/lucide/icons.json")).unwrap_or_default();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    json["icons"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

#[test]
fn there_is_no_icons_rs_and_no_hand_drawn_svg_in_the_admin() {
    let sources = rust_sources();
    assert_eq!(hand_drawn_icon_files(&sources), Vec::<String>::new());
    assert_eq!(
        svg_outside_the_icon_components(&sources),
        Vec::<String>::new()
    );
}

#[test]
fn every_icon_name_used_is_in_the_pinned_set() {
    let sources = rust_sources();
    let used = icon_names(&sources);
    assert!(used.len() >= 30, "found only {} icon names", used.len());
    assert!(pinned().len() > 2000);
    assert_eq!(names_not_in_the_set(&used, &pinned()), Vec::<String>::new());
}

/// The text of a file without its `#[cfg(test)] mod name { … }` blocks (and `#[cfg(test)] mod name;` lines), so a scan sees production code only.
fn without_test_modules(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "#[cfg(test)]".len()..];
        let head_end = after.find(['{', ';']).unwrap_or(after.len());
        let is_mod = after[..head_end].trim_start().starts_with("mod ");
        if !is_mod {
            rest = after;
            continue;
        }
        if after[head_end..].starts_with(';') {
            rest = &after[head_end + 1..];
            continue;
        }
        let mut depth = 0usize;
        let mut end = after.len();
        for (i, c) in after[head_end..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = head_end + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The names a file draws by name: `icons::icon("name", …)`, or a `Look::Icon("name")` that a toolbar gives to its buttons. Space or a
/// line break between `(` and the quote (as rustfmt may write it) still counts; a call whose first argument is not a literal is skipped.
fn chrome_calls(text: &str) -> Vec<String> {
    ["icons::icon(", "Look::Icon("]
        .iter()
        .flat_map(|start| text.split(start).skip(1))
        .filter_map(|rest| rest.trim_start().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

/// The names of the icons the admin draws without waiting for the set (`chrome.rs`: one `("name", "<shapes>")` line each).
fn chrome_names(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("(\""))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

/// `icons::icon` draws only the icons of the chrome: a name missing there is an empty button (the language button of the header,
/// issue #342), so every name written in a call is in `chrome.rs`.
#[test]
fn every_icon_drawn_by_name_is_in_the_chrome() {
    let chrome = fs::read_to_string(root().join("admin/src/components/icons/lucide/chrome.rs"))
        .unwrap_or_default();
    let known = chrome_names(&chrome);
    assert!(known.contains("languages") && known.len() > 40);
    let missing: Vec<String> = rust_sources()
        .iter()
        .filter(|(path, _)| path.starts_with("admin/"))
        .flat_map(|(path, text)| {
            chrome_calls(&with_one_icon_call(path, text))
                .into_iter()
                .map(move |n| (path.clone(), n))
        })
        .filter(|(_, n)| !known.contains(n))
        .map(|(path, n)| format!("{path}: {n}"))
        .collect();
    assert_eq!(missing, Vec::<String>::new());
    // The scan must see literals in the admin's own code (not only in test files), or it checks nothing.
    let literal_outside_tests = rust_sources().iter().any(|(path, text)| {
        path.starts_with("admin/")
            && !path.ends_with("_tests.rs")
            && !path.contains("/tests/")
            && !chrome_calls(&without_test_modules(text)).is_empty()
    });
    assert!(
        literal_outside_tests,
        "no icon is drawn by a literal name outside tests"
    );
    assert_eq!(
        chrome_calls("{icons::icon(\"languages\", 18)} {icons::icon(name, 4)}"),
        vec!["languages"]
    );
    assert_eq!(
        chrome_calls(&without_test_modules(
            "fn a() { icons::icon(\"keep\", 1) }\n#[cfg(test)]\nmod tests {\n fn t() { icons::icon(\"gone\", 1) }\n}\nfn b() { icons::icon(\"also\", 1) }"
        )),
        vec!["keep", "also"]
    );
    assert_eq!(
        chrome_calls("icons::icon(\n    \"globe\",\n    18)} Look::Icon( \"x\")"),
        vec!["globe", "x"]
    );
    assert_eq!(
        chrome_calls("look: Look::Icon(\"letter-b\"),"),
        vec!["letter-b"]
    );
}

#[test]
fn planted_violations_are_found() {
    let sources = [
        file("admin/src/components/icons.rs", "pub fn x() {}\n"),
        file("admin/src/pages/a.rs", "rsx! { svg { path { d: \"M0 0\" } } }\n"),
        file("admin/src/components/icons/logo.rs", "svg { width: \"18\" }\n"),
        file("admin/src/pages/b.rs", "{icons::icon(\"check\", 12)} Lucide { name: \"not-real\", size: 12 }\n"),
        file("admin/src/pages/d.rs", "use crate::components::icons::icon;\nrsx! { {icon(\"bare\", 14)} }\n"),
        file("admin/src/pages/e.rs", "use crate::components::icons as i;\nrsx! { {i::icon(\"aliased\", 14)} }\n"),
        file("admin/src/pages/f.rs", "use crate::other::icon;\n{icon(\"no-icon\", 14)}\n"),
        file("admin/src/pages/c.rs", "label: icon: \"circle-dashed\",\n"),
        file(
            "admin/src/presentation/shared/values.rs",
            "pub fn badge_icon(colour: &str) -> &'static str {\n    match colour {\n        \"green\" => \"circle-check\",\n        _ => \"made-up\",\n    }\n}\n",
        ),
        // Closest test: this one; two calls on one line and a call over two lines are more planted cases of the same scan (#1796).
        file("admin/src/pages/g.rs", "{if on { icons::icon(\"check\", 16) } else { icons::icon(\"eyee\", 16) }}\n"),
        file("admin/src/pages/h.rs", "{icons::icon(\n    \"split-name\",\n    16,\n)}\n"),
        file("admin/src/pages/i.rs", "Lucide {\n    name: \"lucide-split\",\n    size: 16,\n}\n"),
        file("admin/src/pages/j.rs", "Lucide { size: 16, name: \"lucide-late\" }\n"),
        file("admin/src/pages/k.rs", "Lucide  {  name:  \"lucide-spaced\" }\n"),
        file("admin/src/pages/l.rs", "icon:\n    \"icon-split\",\n"),
        file("crates/services/src/seed/x.rs", "icon: \"users\".into(),\n"),
        file("crates/api/src/y.rs", "icon: \"nowhere\"\n"),
    ];
    assert_eq!(
        hand_drawn_icon_files(&sources),
        vec!["admin/src/components/icons.rs"]
    );
    assert_eq!(
        svg_outside_the_icon_components(&sources),
        vec!["admin/src/pages/a.rs"]
    );
    let used = icon_names(&sources);
    let known: BTreeSet<String> = ["check", "circle-dashed", "circle-check", "users"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        names_not_in_the_set(&used, &known),
        vec![
            "admin/src/pages/b.rs: not-real",
            "admin/src/pages/d.rs: bare",
            "admin/src/pages/e.rs: aliased",
            "admin/src/pages/g.rs: eyee",
            "admin/src/pages/h.rs: split-name",
            "admin/src/pages/i.rs: lucide-split",
            "admin/src/pages/j.rs: lucide-late",
            "admin/src/pages/k.rs: lucide-spaced",
            "admin/src/pages/l.rs: icon-split",
            "admin/src/presentation/shared/values.rs: made-up"
        ]
    );
}
