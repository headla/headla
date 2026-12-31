//! The colour tokens against WCAG 2.2: every pair of both themes passes AA, body text and links reach AAA, the brand is
//! navy, white and cornflower, and no teal is left.

use super::*;

#[test]
fn every_text_and_control_pair_of_the_light_theme_passes_wcag_2_2_aa() {
    let (light, _) = themes();
    assert_eq!(failures(&light, false), Vec::<String>::new());
}

#[test]
fn every_text_and_control_pair_of_the_dark_theme_passes_wcag_2_2_aa() {
    let (_, dark) = themes();
    assert_eq!(failures(&dark, true), Vec::<String>::new());
}

#[test]
fn the_light_theme_is_white_ink_and_the_cornflower_of_the_brand() {
    let (light, _) = themes();
    let get = |n: &str| light.get(n).map(String::as_str);
    assert_eq!(get("--surface"), Some("#ffffff"));
    assert_eq!(get("--primary"), Some("#2f6fe0"));
    assert_eq!(get("--on-primary"), Some("#fff"));
    assert!(
        !light.contains_key("--brand"),
        "the teal brand token is gone"
    );
}

#[test]
fn the_dark_theme_is_navy_ink_and_the_cornflower_of_the_brand() {
    let (_, dark) = themes();
    let get = |n: &str| dark.get(n).map(String::as_str);
    assert_eq!(get("--page"), Some("#030409"));
    assert_eq!(get("--surface"), Some("#0e131f"));
    assert_eq!(get("--gray-1"), Some("#192234"));
    assert_eq!(get("--gray-9"), Some("#e9edf3"));
    assert_eq!(get("--primary"), Some("#5a9bfc"));
}

#[test]
fn no_teal_is_left_in_either_theme() {
    let (light, dark) = themes();
    assert_eq!(teal_tokens(&light), Vec::<String>::new());
    assert_eq!(teal_tokens(&dark), Vec::<String>::new());
    for file in [
        include_str!("../../styles/tokens/light.css"),
        include_str!("../../styles/tokens/dark.css"),
    ] {
        let text = file.to_lowercase();
        for old in ["teal", "0e9f8e", "0a7a6e", "38d9c4", "14, 159, 142"] {
            assert!(!text.contains(old), "the token files still say {old}");
        }
    }
}

#[test]
fn the_teal_finder_finds_teal_and_leaves_blue_and_grey_alone() {
    let teal: Tokens = [("--a".to_string(), "#0e9f8e".to_string())].into();
    assert_eq!(teal_tokens(&teal), vec!["--a: #0e9f8e".to_string()]);
    let rest: Tokens = [
        ("--b".to_string(), "#2f6fe0".to_string()),
        ("--c".to_string(), "#5a9bfc".to_string()),
        ("--d".to_string(), "#7a869b".to_string()),
        ("--e".to_string(), "#237a35".to_string()),
    ]
    .into();
    assert_eq!(teal_tokens(&rest), Vec::<String>::new());
}

#[test]
fn the_logo_tokens_follow_the_theme() {
    let (light, dark) = themes();
    assert!(light["--logo"].contains("headla-mark-colour-on-light.svg"));
    assert!(dark["--logo"].contains("headla-mark-colour-on-dark.svg"));
    assert_eq!(light["--logo-ring"], "#2f6fe0");
    assert_eq!(dark["--logo-ring"], "#5a9bfc");
}

#[test]
fn the_colour_maths_matches_the_wcag_examples() {
    // Black on white is 21:1, and white on #767676 is 4.54:1 (the well-known AA boundary).
    let (white, black) = ((255.0, 255.0, 255.0), (0.0, 0.0, 0.0));
    assert!((ratio(white, black) - 21.0).abs() < 0.01);
    assert!((ratio(white, (118.0, 118.0, 118.0)) - 4.54).abs() < 0.01);
    assert_eq!(parse("#fff"), Some(((255.0, 255.0, 255.0), 1.0)));
    assert_eq!(
        parse("rgba(90, 155, 252, 0.16)"),
        Some(((90.0, 155.0, 252.0), 0.16))
    );
}

#[test]
fn every_token_the_pairs_name_exists_in_both_themes() {
    // Every token of the pairs, the 7:1 pairs and the extra pairs is in both token files and reads as a colour, so a renamed
    // or removed token fails here instead of leaving its pair unchecked.
    let (light, dark) = themes();
    assert_eq!(unresolved(&light), Vec::<String>::new(), "light");
    assert_eq!(unresolved(&dark), Vec::<String>::new(), "dark");
}
