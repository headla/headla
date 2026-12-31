//! A page never sets its own width (issue #495): the page kind (list or form) does, through the shared page frame. Closest existing test:
//! `styles.rs` (a rule over the admin's Rust and style files, shown on planted text too): the real tree passes, and a planted page that
//! sets a width is named.

use headla_arch::page_widths::{
    date_columns_with_fixed_width, page_widths_in_styles, widths_set_by_pages,
};
use headla_arch::source_scan::{files, root};

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn no_page_of_a_feature_sets_a_width_of_its_own() {
    let sources = files("admin/src/features", &["rs"]);
    assert!(sources.len() >= 100, "{} files", sources.len());
    assert_eq!(widths_set_by_pages(&sources), Vec::<String>::new());
}

#[test]
fn no_stylesheet_of_a_feature_gives_a_page_a_width_of_its_own() {
    let sources = files("admin/styles/features", &["css"]);
    assert!(sources.len() >= 8, "{} files", sources.len());
    assert_eq!(page_widths_in_styles(&sources), Vec::<String>::new());
    // A planted page width is named; the width of a part (an input) is not.
    let planted = pair(
        "admin/styles/features/a.css",
        ".a-layout { max-width: 720px; }\n.b-toolbar .input { max-width: 17.5rem; }\n@media (max-width: 900px) {\n",
    );
    assert_eq!(page_widths_in_styles(&[planted]).len(), 1);
}

#[test]
fn the_page_frame_and_the_stylesheet_hold_the_widths_of_the_kinds() {
    let css = std::fs::read_to_string(root().join("admin/styles/layout/form-page.css"))
        .unwrap_or_default();
    for kind in ["form", "form-rail"] {
        assert!(css.contains(&format!("data-kind=\"{kind}\"")), "{kind}");
    }
    assert!(css.contains("--form-width: 55rem"));
}

#[test]
fn a_planted_width_is_found_in_every_notation_and_other_styles_are_not() {
    for yes in [
        r#"div { style: "width:320px", "x" }"#,
        r#"div { style: "flex:1;min-width:280px", "x" }"#,
        r#"div { class: "row", style: "max-width: 320px;gap:4px", "x" }"#,
    ] {
        let found = widths_set_by_pages(&[pair("admin/src/features/a/pages/b.rs", yes)]);
        assert_eq!(found.len(), 1, "{yes}: {found:?}");
    }
    for no in [
        r#"div { style: "margin:0;gap:4px", "x" }"#,
        r#"div { style: "border-width:1px", "x" }"#,
        r#"let width: u32 = 3;"#,
        r#"// style: "width:3px""#,
        // A longer property name that ends in max-/min-width is another property, whatever the character before it.
        r#"div { style: "xmax-width:3px", "x" }"#,
        r#"div { style: "x-max-width:3px", "x" }"#,
        r#"div { style: "x-min-width:3px", "x" }"#,
    ] {
        let found = widths_set_by_pages(&[pair("admin/src/features/a/pages/b.rs", no)]);
        assert!(found.is_empty(), "{no}: {found:?}");
    }
    // Only the features are checked: the shared components draw their own sizes, and a test file is left out.
    let own = r#"div { style: "width:3px", "x" }"#;
    assert!(widths_set_by_pages(&[pair("admin/src/components/a.rs", own)]).is_empty());
    assert!(widths_set_by_pages(&[pair("admin/src/features/a/b_tests.rs", own)]).is_empty());
}

#[test]
fn no_date_column_has_a_fixed_pixel_width() {
    // Issue #981: the date layout follows the language, so a date column is sized by `date_width`, never by a number.
    let sources = files("admin/src/features", &["rs"]);
    assert_eq!(
        date_columns_with_fixed_width(&sources),
        Vec::<String>::new()
    );
    let bad = r#"Column::new("expires", &t!("x"))
    .sortable()
    .min(108),
Column::new("name", "Name").min(116),"#;
    let good = r#"Column::new("created", "C").min(date_width(Style::Date)), Column::new("role", "R").min(96),"#;
    let found = date_columns_with_fixed_width(&[pair("admin/src/features/a/pages/b.rs", bad)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        date_columns_with_fixed_width(&[pair("admin/src/features/a/pages/b.rs", good)]).is_empty()
    );
    // A named constant is a fixed number too.
    let constant = r#"Column::new("timestamp", "When").min(WHEN).grow(),"#;
    assert_eq!(
        date_columns_with_fixed_width(&[pair("admin/src/features/a/b.rs", constant)]).len(),
        1
    );
    // A table sized by field kind (`sizing()`) must not give a date kind a number either (round 1 of #981: `"dateTime" => (200, false)`).
    let kinds = "pub fn sizing(f: &F) -> (u32, bool) {\n    match f.kind.as_str() {\n        \"boolean\" => (104, false),\n        \"dateTime\" => (200, false),\n        \"date\" | \"time\" => (date_width(Style::Date), false),\n        _ => (120, false),\n    }\n}\n";
    let found = date_columns_with_fixed_width(&[pair("admin/src/features/a/pages/rows.rs", kinds)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("dateTime"), "{found:?}");
    let ok = kinds.replace("(200, false)", "(date_width(Style::DateTime), false)");
    assert!(
        date_columns_with_fixed_width(&[pair("admin/src/features/a/pages/rows.rs", &ok)])
            .is_empty()
    );
}
