//! The expectations of the brand step are the brand: navy, white and cornflower, the two logo files, no teal.

use super::*;

#[test]
fn the_expected_tokens_are_the_brand_colours() {
    let get = |n: &str| TOKENS.iter().find(|t| t.0 == n).copied();
    assert_eq!(get("--primary"), Some(("--primary", "#2f6fe0", "#5a9bfc")));
    assert_eq!(get("--page").map(|t| t.2), Some("#030409"));
    assert_eq!(get("--surface").map(|t| t.2), Some("#0e131f"));
    assert_eq!(get("--gray-9").map(|t| t.2), Some("#e9edf3"));
}

#[test]
fn the_old_brand_pattern_finds_teal_and_the_old_shades() {
    let re = OLD_BRAND.trim_start_matches('/').trim_end_matches("/i");
    for old in ["teal", "#0e9f8e", "#0a7a6e", "#38d9c4", "#087568"] {
        assert!(re.split('|').any(|p| p == old), "{old}");
    }
}

#[test]
fn the_two_logo_files_are_the_ones_of_the_issue() {
    assert_eq!(MARK_LIGHT, "headla-mark-colour-on-light.svg");
    assert_eq!(MARK_DARK, "headla-mark-colour-on-dark.svg");
    assert!(mark_js(".x").contains("brand\\/"));
}
