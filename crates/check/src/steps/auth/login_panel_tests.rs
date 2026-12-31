//! The verdict on the sign-in panel (issue #32): the stars and the two navy layers pass; the "H" tile and the three short
//! lines of the #18 artwork, and any other way of drawing a mark, fail.

use super::*;

const STAR: &str = "rgba(255, 255, 255, 0.7)";
const CLEAR: &str = "rgba(0, 0, 0, 0)";

/// The background of the panel as the browser reports it for the stylesheet of the brand (#209).
fn stars_and_navy() -> String {
    let stars = [
        "1.5px 1.5px at 12% 18%",
        "1px 1px at 27% 71%",
        "1.5px 1.5px at 38% 34%",
        "1px 1px at 52% 86%",
        "2px 2px at 63% 14%",
        "1px 1px at 71% 58%",
        "1.5px 1.5px at 84% 27%",
        "1px 1px at 91% 78%",
        "1px 1px at 7% 52%",
        "1.5px 1.5px at 46% 6%",
    ];
    let mut layers: Vec<String> = stars
        .iter()
        .map(|s| format!("radial-gradient({s}, {STAR}, {CLEAR})"))
        .collect();
    layers.push(format!(
        "radial-gradient(60% 45% at 50% 46%, rgba(47, 111, 224, 0.35), {CLEAR} 70%)"
    ));
    layers.push(
        "radial-gradient(at 50% 40%, rgb(22, 32, 58), rgb(11, 17, 32) 45%, rgb(3, 4, 9) 85%)".into(),
    );
    layers.join(", ")
}

/// The panel as the brand draws it: one logo, no text, no pseudo-element content, no shadow, no border.
fn clean() -> Panel {
    Panel {
        layers: stars_and_navy(),
        children: 1,
        text: 0,
        pseudo: vec!["none".into(); 6],
        logo_children: 0,
        logo_layers: "url(\"http://127.0.0.1/admin/brand/headla-mark-colour-on-dark.svg\")".into(),
        shadows: vec!["none".into(); 3],
        borders: vec!["0px".into(); 3],
        dark: false,
    }
}

#[test]
fn the_panel_of_the_brand_has_no_marks() {
    assert_eq!(marks_fault(&clean()), None);
}

#[test]
fn lines_drawn_in_the_background_are_marks() {
    for line in [
        "linear-gradient(rgb(255, 255, 255), rgb(255, 255, 255))",
        "repeating-linear-gradient(90deg, rgb(255, 255, 255) 0px, rgb(255, 255, 255) 2px)",
        "conic-gradient(rgb(255, 255, 255), rgba(0, 0, 0, 0))",
        "radial-gradient(220px 3px at 10% 19%, rgb(255, 255, 255) 50%, rgba(0, 0, 0, 0) 51%)",
        "radial-gradient(100% 0.5% at 10% 19%, rgb(255, 255, 255), rgba(0, 0, 0, 0))",
        "url(\"http://127.0.0.1/admin/signin-art.svg\")",
    ] {
        let mut p = clean();
        p.layers = format!("{line}, {}", p.layers);
        assert!(marks_fault(&p).is_some(), "{line}");
    }
}

#[test]
fn a_missing_star_or_a_third_navy_layer_is_not_the_brand() {
    let layers = stars_and_navy();
    let mut p = clean();
    p.layers = layers
        .split_once("), ")
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_default();
    assert!(marks_fault(&p).is_some(), "nine stars");
    p.layers = format!("radial-gradient(at 50% 50%, rgb(0, 0, 0), rgb(1, 1, 1)), {layers}");
    assert!(marks_fault(&p).is_some(), "three navy layers");
}

#[test]
fn a_tile_drawn_by_a_pseudo_element_or_a_child_is_a_mark() {
    for at in 0..6 {
        let mut p = clean();
        p.pseudo[at] = "\"\"".into();
        assert!(marks_fault(&p).is_some(), "pseudo-element {at}");
    }
    let mut p = clean();
    p.logo_children = 1;
    assert!(marks_fault(&p).is_some(), "a child of the logo");
    let mut p = clean();
    p.children = 2;
    assert!(marks_fault(&p).is_some(), "a second child of the panel");
    let mut p = clean();
    p.text = 1;
    assert!(marks_fault(&p).is_some(), "the letter H");
}

#[test]
fn a_tile_drawn_by_a_shadow_a_border_or_a_second_logo_layer_is_a_mark() {
    let mut p = clean();
    p.shadows[1] = "rgba(255, 255, 255, 0.18) 120px 190px 0px 0px".into();
    assert!(marks_fault(&p).is_some(), "box-shadow");
    let mut p = clean();
    p.borders[2] = "3px".into();
    assert!(marks_fault(&p).is_some(), "border");
    let mut p = clean();
    p.logo_layers = format!("linear-gradient(rgb(255, 255, 255), rgb(255, 255, 255)), {}", p.logo_layers);
    assert!(marks_fault(&p).is_some(), "a layer behind the logo");
}

/// The rule of the sign-in and setup steps (issue #1374): a page that names the version anywhere in its text is found, the footer it had
/// among them.
#[test]
fn a_page_that_names_the_version_is_found() {
    let version = admin_version();
    assert!(names_the_version(&format!("Welcome back\nHeadla v{version}")));
    assert!(!names_the_version("Headla\nWelcome back\nSign in to manage your content."));
}

/// The version the steps look for is the admin's own `CARGO_PKG_VERSION`, read from its manifest.
#[test]
fn the_expected_version_is_the_admins() {
    let manifest = include_str!("../../../../../admin/Cargo.toml");
    let line = format!("version = \"{}\"", admin_version());
    assert!(manifest.lines().any(|l| l == line), "{line} is not in admin/Cargo.toml");
    assert!(!admin_version().is_empty());
    assert_eq!(version_of("[package]\nname = \"x\"\nversion = \"0.2.0-rc.1\"\n"), "0.2.0-rc.1");
    assert_eq!(version_of("[package]\nname = \"x\"\n"), "");
}
