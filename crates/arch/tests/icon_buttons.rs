//! Every icon-only button of the admin has a name a screen reader gets, and no native title (issues #511 and #1247).

use headla_arch::icon_buttons::icon_buttons_without_a_label;
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

/// Every icon-only button of the admin (issue #511) says what it does: it has an `aria-label` (or a `label:` for a menu button) and no
/// `title:` of its own, because the one tooltip layer shows the label on hover and on keyboard focus and a native title would show a
/// second tooltip beside it. Closest existing test: `planted_violations_are_found` in `icons.rs` (planted text for the icon rules); it cannot be
/// extended because that test plants icon names, not buttons.
#[test]
fn every_icon_only_button_has_a_label_and_no_native_title() {
    let sources = rust_sources();
    assert_eq!(icon_buttons_without_a_label(&sources), Vec::<String>::new());
    let seen = sources
        .iter()
        .filter(|(p, t)| p.starts_with("admin/src/") && t.contains("icon-btn"))
        .count();
    assert!(
        seen >= 10,
        "the scan sees only {seen} files with icon buttons"
    );
}

#[test]
fn a_planted_icon_button_without_a_label_or_with_a_title_is_found() {
    let bad = "rsx! {\n    button { class: \"btn icon-btn\", r#type: \"button\", onclick: go, {icons::icon(\"x\", 16)} }\n}\n";
    let titled = "rsx! { button { class: if on { \"btn icon-btn a\" } else { \"btn icon-btn\" }, \"aria-label\": \"Close\", title: \"Close\", \"x\" } }";
    let menu =
        "rsx! { PopoverButton { id: \"m\", class: \"btn icon-btn\", {icons::icon(\"x\", 1)} } }";
    let good = "rsx! { button { class: \"btn icon-btn\", \"aria-label\": t!(\"a\"), \"x\" }\n PopoverButton { class: \"btn icon-btn\", label: l, \"x\" } }";
    let bare = "rsx! { button { class: \"btn\", onclick: go, {icons::icon(\"x\", 16)} } }";
    let lucide = "rsx! { a { href: \"/x\", Lucide { name: \"x\" } } }";
    let with_text = "rsx! { button { class: \"btn\", {icons::icon(\"x\", 16)} \"Save\" } button { class: \"btn\", {icons::icon(\"x\", 1)} span { \"Go\" } } }";
    // A child that carries a title or a label must not fail a correct button, nor rescue an unlabelled one.
    let child_title = "rsx! { button { class: \"btn icon-btn\", \"aria-label\": \"Close\", span { title: \"x\" } } }";
    let child_label = "rsx! { PopoverButton { class: \"btn icon-btn\", Foo { label: x } } }";
    // An icon drawn inside a `match` or `if` arm still makes the button icon-only (the rich-text toolbar, the password eye).
    let in_match = "rsx! { button { class: \"btn\", \"aria-label\": \"Bold\", match look { Look::Icon(i) => icons::icon(i, 16), _ => rsx! { span { \"B\" } } } } }";
    let in_if = "rsx! { button { class: \"btn\", \"aria-label\": \"Show\", if shown() { {icons::icon(\"eye-off\", 16)} } else { {icons::icon(\"eye\", 16)} } } }";
    let found = icon_buttons_without_a_label(&[
        file("admin/src/m.rs", in_match),
        file("admin/src/n.rs", in_if),
        file("admin/src/a.rs", bad),
        file("admin/src/b.rs", titled),
        file("admin/src/c.rs", menu),
        file("admin/src/d.rs", good),
        file("admin/src/e_tests.rs", bad),
        file("admin/src/f.rs", bare),
        file("admin/src/g.rs", lucide),
        file("admin/src/h.rs", with_text),
        file("admin/src/i.rs", child_title),
        file("admin/src/j.rs", child_label),
    ]);
    assert_eq!(found.len(), 8, "{found:?}");
    assert!(found
        .iter()
        .any(|f| f.starts_with("admin/src/m.rs:1: ") && f.contains("icon-btn")));
    assert!(found
        .iter()
        .any(|f| f.starts_with("admin/src/n.rs:1: ") && f.contains("icon-btn")));
    let found: Vec<String> = found
        .into_iter()
        .filter(|f| !f.contains("/m.rs") && !f.contains("/n.rs"))
        .collect();
    assert!(found[0].starts_with("admin/src/a.rs:2: ") && found[0].contains("aria-label"));
    assert!(found[1].starts_with("admin/src/b.rs:1: ") && found[1].contains("title"));
    assert!(found[2].starts_with("admin/src/c.rs:1: "));
    assert!(found[3].starts_with("admin/src/f.rs:1: ") && found[3].contains("icon-btn"));
    assert!(found[4].starts_with("admin/src/g.rs:1: "));
    assert!(found[5].starts_with("admin/src/j.rs:1: "), "{found:?}");
}

// Closest test: the one above (planted buttons); this one plants character literals, which it does not.
#[test]
fn a_character_literal_in_a_button_neither_panics_the_scan_nor_moves_its_braces() {
    let key = "rsx! { button { class: \"btn icon-btn\", \"aria-label\": if c == '⌘' { \"A\" } else { \"B\" }, {icons::icon(\"x\", 16)} } }";
    let brace = "rsx! { button { class: \"btn icon-btn\", onclick: move |_| { let _ = '}'; }, {icons::icon(\"x\", 16)} } }";
    let found =
        icon_buttons_without_a_label(&[file("admin/src/k.rs", key), file("admin/src/l.rs", brace)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("admin/src/l.rs:1: "), "{found:?}");
}

/// What the rule says about one planted element in a file that starts with `head`.
fn verdict(head: &str, element: &str) -> Vec<String> {
    let text = format!("{head}rsx! {{ {element} }}");
    icon_buttons_without_a_label(&[file("admin/src/a.rs", &text)])
}

// Closest test: `a_planted_icon_button_without_a_label_or_with_a_title_is_found`; it plants the plain form of each fault and is at the
// length limit of a function. This one plants properties that only look like a name or a title.
#[test]
fn only_a_real_name_counts_and_a_property_is_a_whole_word() {
    let icon = "{icons::icon(\"x\", 1)}";
    let unnamed = [
        format!("a {{ class: \"icon-btn\", label: x, {icon} }}"),
        format!("button {{ class: \"icon-btn\", label: x, {icon} }}"),
        format!("button {{ class: \"icon-btn\", subtitle: s, {icon} }}"),
        format!("PopoverButton {{ class: \"icon-btn\", sublabel: x, {icon} }}"),
        format!("PopoverButton {{ class: \"icon-btn, label: x\", {icon} }}"),
        format!("PopoverButton {{ class: \"icon-btn\", id: f(1, label::of(x)), {icon} }}"),
        format!("PopoverButton {{ class: \"icon-btn\", label::of(x), {icon} }}"),
        // An `if` with no block after it: the scan looked for its end from a wrong place and stopped with a panic.
        format!("button {{ class: \"icon-btn\", {icon} if on }}"),
    ];
    for element in unnamed {
        let found = verdict("", &element);
        assert_eq!(found.len(), 1, "{element}: {found:?}");
        assert!(
            found[0].contains("needs an aria-label"),
            "{element}: {found:?}"
        );
    }
    let named = "PopoverButton { class: \"icon-btn\", on: f(',', [1, 2]), label: x,";
    let fine = verdict("", &format!("{named} subtitle: s, {icon} }}"));
    assert_eq!(fine, Vec::<String>::new());
    for title in ["title: s", "\"title\": s"] {
        let found = verdict("", &format!("{named} {title}, {icon} }}"));
        assert_eq!(found.len(), 1, "{title}: {found:?}");
        assert!(found[0].contains("has no title"), "{title}: {found:?}");
    }
}

// Closest test: `a_planted_icon_button_without_a_label_or_with_a_title_is_found`; it draws each icon as `icons::icon(` or `Lucide {`.
// This one needs a file with imports for each case, and that test plants elements only.
#[test]
fn an_icon_counts_however_its_helper_is_written() {
    let import = "use crate::components::{icons::{icon, logo}, Popover};\n";
    let alias = "use crate::components::icons::icon as draw;\n";
    let glob = "use crate::components::lucide::*;\n";
    let other = "use crate::other::icon;\n";
    let near = "use crate::my_icons::icon;\n";
    let icons = [
        (import, "{icon(\"x\", 1)}"),
        (import, "if on { {icon(\"x\", 1)} }"),
        (alias, "{draw(\"x\", 1)}"),
        (glob, "{icon(\"x\", 1)}"),
        ("", "{crate::components::icons::icon(\"x\", 1)}"),
        ("", "{lucide::icon(\"x\", 1)}"),
    ];
    for (head, child) in icons {
        let found = verdict(head, &format!("button {{ class: \"btn\", {child} }}"));
        assert_eq!(found.len(), 1, "{head}{child}: {found:?}");
        let line = 1 + head.matches('\n').count();
        let start = format!("admin/src/a.rs:{line}: ");
        assert!(found[0].starts_with(&start), "{head}{child}: {found:?}");
        assert!(
            found[0].contains("has the class"),
            "{head}{child}: {found:?}"
        );
    }
    let others = [
        (import, "if on { {thing.icon(\"x\")} }"),
        (import, "if on { {logo(1)} }"),
        (alias, "if on { {icon(1)} }"),
        (other, "if on { {icon(\"x\", 1)} }"),
        ("", "if on { {other::icon(\"x\", 1)} }"),
        (near, "if on { {icon(\"x\", 1)} }"),
        ("", "if on { {icons::logo(1)} }"),
        ("", "{icons::icon(1)} if on { \"Save\" } {icons::icon(2)}"),
    ];
    for (head, child) in others {
        let found = verdict(head, &format!("button {{ class: \"btn\", {child} }}"));
        assert_eq!(found, Vec::<String>::new(), "{head}{child}");
    }
}

// Closest test: `an_icon_counts_however_its_helper_is_written`; it is about the helper `icon(` and is at the length limit of a function.
// This one draws the icon with a component.
#[test]
fn an_icon_component_counts_at_the_buttons_level_and_in_an_arm() {
    let icons = [
        "if on { Lucide { name: \"x\" } }",
        "match on { true => rsx! { Lucide { name: \"x\" } }, _ => rsx! {} }",
        "Lucide{ name: \"x\" }",
        "CollectionIcon { name: n, icon: i, color: c }",
        "CollectionTile { icon: i, color: c }",
        "if on { CollectionTile { icon: i, color: c } }",
        "HitIcon { collection }",
        "Arrow {}",
    ];
    for child in icons {
        let found = verdict("", &format!("button {{ class: \"btn\", {child} }}"));
        assert_eq!(found.len(), 1, "{child}: {found:?}");
        assert!(found[0].contains("has the class"), "{child}: {found:?}");
    }
    let icon = "{icons::icon(\"x\", 1)}";
    let others = [
        "CollectionIcon { name: n } \"Save\"".to_string(),
        format!("{icon} MyLucide {{ name: n }}"),
        format!("{icon} if on {{ MyLucide {{ name: n }} }}"),
        format!("{icon} if on {{ LucideNote {{ text }} }}"),
    ];
    for child in others {
        let found = verdict("", &format!("button {{ class: \"btn\", {child} }}"));
        assert_eq!(found, Vec::<String>::new(), "{child}");
    }
}

// Closest test: `an_icon_counts_however_its_helper_is_written`; it plants every case in one file outside the icons module, and here the
// path of the file decides what `super::` and `self::` mean.
#[test]
fn an_icon_counts_through_a_module_alias_and_a_relative_path() {
    let page = "admin/src/features/a.rs";
    let picker = "admin/src/components/icons/lucide/picker.rs";
    let home = "admin/src/components/icons/mod.rs";
    let alias = "use crate::components::icons as i;\n";
    let judged = |path: &str, head: &str, call: &str| {
        let text =
            format!("{head}rsx! {{ button {{ class: \"btn\", if on {{ {{{call}}} }} }} }}\n");
        icon_buttons_without_a_label(&[file(path, &text)]).len()
    };
    let icons = [
        (page, alias, "i::icon(\"x\", 1)"),
        (page, alias, "i::lucide::icon(\"x\", 1)"),
        (
            page,
            "use crate::components::icons::{self as i};\n",
            "i::icon(\"x\", 1)",
        ),
        (
            page,
            "use i::icon as draw;\nuse crate::components::icons as i;\n",
            "draw(\"x\", 1)",
        ),
        (picker, "use super::icon;\n", "icon(\"x\", 1)"),
        (picker, "use super::*;\n", "icon(\"x\", 1)"),
        (picker, "use super::super::icon;\n", "icon(\"x\", 1)"),
        (picker, "use super::icon::{icon, tint};\n", "icon(\"x\", 1)"),
        (picker, "", "super::icon(\"x\", 1)"),
        (home, "", "self::icon(\"x\", 1)"),
        (home, "use self::lucide::icon as draw;\n", "draw(\"x\", 1)"),
    ];
    for (path, head, call) in icons {
        assert_eq!(judged(path, head, call), 1, "{path}: {head}{call}");
    }
    let others = [
        (page, "use super::icon;\n", "icon(\"x\", 1)"),
        (page, "use crate::other as i;\n", "i::icon(\"x\", 1)"),
        (page, alias, "i::logo(1)"),
        (page, alias, "i(1)"),
        (picker, "use super::super::super::icon;\n", "icon(\"x\", 1)"),
        (picker, "", "self::icon(\"x\", 1)"),
        (picker, "use super::chrome::icon;\n", "icon(\"x\", 1)"),
    ];
    for (path, head, call) in others {
        assert_eq!(judged(path, head, call), 0, "{path}: {head}{call}");
    }
}
