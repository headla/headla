//! The size of the text and the font of each person (issue #269). Every length of the stylesheet is relative to the root size (rem), so the
//! size a person chose grows the whole admin; the words of the sizes and fonts are the same in the core, the stylesheet and the script
//! that runs before the first paint and the database; the bundled font has its licence. The closest tests are in `styles.rs` (the font stack and the
//! colours): they are about one stack and one notation, and that file is at the size limit.

use headla_arch::source_scan::{files, root};
use headla_core::users::reading::{FONTS, TEXT_SIZES};

#[path = "reading_styles/lengths.rs"]
mod lengths;

#[test]
fn every_length_of_the_stylesheet_is_relative_to_the_root_size() {
    let all: Vec<String> = files("admin/styles", &["css"])
        .iter()
        .flat_map(|(path, css)| lengths::faults(path, css))
        .collect();
    assert_eq!(
        all,
        Vec::<String>::new(),
        "write a length in rem (N px is N/16 rem), so the text size of an account grows it; what belongs to a fixed 44 px target stays in px"
    );
}

/// The text of a file of the repository ("" when it is missing, so the checks that read it fail on their own words).
fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_default()
}

#[test]
fn the_sizes_and_fonts_of_the_core_have_their_rules_in_the_stylesheet() {
    let css = read("admin/styles/base/reading.css");
    for (id, percent) in TEXT_SIZES {
        let rule = format!(
            "html[data-text-size=\"{id}\"] {{ --text-scale: {}; }}",
            f64::from(percent) / 100.0
        );
        // The default is the root size itself: it has no rule.
        assert!(
            css.contains(&rule) || percent == 100,
            "reading.css lacks `{rule}`"
        );
    }
    assert!(
        !css.contains("data-text-size=\"default\""),
        "the default size has no rule of its own"
    );
    for font in FONTS.iter().filter(|f| **f != "default") {
        assert!(
            css.contains(&format!("html[data-font=\"{font}\"] body")),
            "reading.css has a rule for the {font} font"
        );
    }
}

#[test]
fn the_sizes_and_fonts_of_the_core_are_listed_by_the_script_of_the_first_paint() {
    let script = read("admin/assets/theme-init.js");
    let sizes: Vec<String> = TEXT_SIZES
        .iter()
        .map(|(id, _)| format!("\"{id}\""))
        .collect();
    let fonts: Vec<String> = FONTS.iter().map(|f| format!("\"{f}\"")).collect();
    assert!(
        script.contains(&format!(
            "[{}].indexOf(reading.text_size)",
            sizes.join(", ")
        )),
        "theme-init.js lists the sizes"
    );
    assert!(
        script.contains(&format!("[{}].indexOf(reading.font)", fonts.join(", "))),
        "theme-init.js lists the fonts"
    );
}

#[test]
fn the_sizes_and_fonts_of_the_core_have_their_messages_in_english() {
    // The account page builds its options from the two lists, so each word needs its messages (`users-account-text-size-{id}`,
    // `users-account-font-{id}`).
    let keys = headla_arch::messages::catalogue_keys(&read("admin/locales/en.ftl"));
    let words = TEXT_SIZES
        .iter()
        .map(|(id, _)| format!("users-account-text-size-{id}"))
        .chain(FONTS.iter().map(|id| format!("users-account-font-{id}")));
    for key in words {
        assert!(keys.contains(&key), "en.ftl lacks `{key}`");
    }
}

/// The words of `CHECK (<column> IN ('a', 'b'))` in the migrations, in order.
fn check_words(sql: &str, column: &str) -> Vec<String> {
    let marker = format!("CHECK ({column} IN (");
    let Some(at) = sql.find(&marker) else {
        return vec![];
    };
    let list = sql[at + marker.len()..].split(')').next().unwrap_or("");
    list.split(',')
        .map(|w| w.trim().trim_matches('\'').to_string())
        .collect()
}

#[test]
fn the_sizes_and_fonts_of_the_core_are_the_words_the_database_accepts() {
    // A word the core lists but the database refuses would fail every save of it with a database error instead of a 400.
    let sql = read("migrations/0001_initial.sql");
    let sizes: Vec<String> = TEXT_SIZES.iter().map(|(id, _)| id.to_string()).collect();
    let fonts: Vec<String> = FONTS.iter().map(|f| f.to_string()).collect();
    assert_eq!(
        check_words(&sql, "text_size"),
        sizes,
        "migrations: text_size"
    );
    assert_eq!(check_words(&sql, "font"), fonts, "migrations: font");
}

#[test]
fn the_high_legibility_font_is_bundled_with_its_licence_and_named_in_the_notice() {
    let fonts =
        std::fs::read_to_string(root().join("admin/styles/base/fonts.css")).unwrap_or_default();
    for file in [
        "AtkinsonHyperlegible-latin-400.woff2",
        "AtkinsonHyperlegible-latin-700.woff2",
        "AtkinsonHyperlegible-latin-ext-400.woff2",
        "AtkinsonHyperlegible-latin-ext-700.woff2",
    ] {
        assert!(
            root().join("admin/assets/fonts").join(file).is_file(),
            "{file} is bundled"
        );
        assert!(
            fonts.contains(&format!("/admin/fonts/{file}")),
            "fonts.css declares {file}"
        );
    }
    assert!(!fonts.contains("http"), "no font is loaded from outside");
    assert!(
        root().join("admin/assets/fonts/OFL-Atkinson.txt").is_file(),
        "the SIL licence of Atkinson Hyperlegible is bundled"
    );
    let notice = std::fs::read_to_string(root().join("NOTICE")).unwrap_or_default();
    assert!(
        notice.contains("Atkinson Hyperlegible") && notice.contains("OFL-Atkinson.txt"),
        "NOTICE names the font"
    );
}
