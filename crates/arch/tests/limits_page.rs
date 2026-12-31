//! `docs/limits.md` lists every public limit with the number of the code (issue #1509; OWASP ASVS 5.0.0 V2.1.3 and V2.3.2).
//!
//! A new file: the closest test, `the_table_of_the_install_page_names_every_variable_the_configuration_reads_and_no_other` in
//! `env_table.rs`, compares the names of variables; here the numbers of constants are read from the code and compared too, and that
//! reading needs planted cases of its own.

use headla_arch::env_table::{read_by_the_configuration, variables_in};
use headla_arch::limits::page::faults;
use headla_arch::limits::{constants, Constant, INTERNAL};
use headla_arch::source_scan::{root, rust_sources};
use std::collections::BTreeMap;
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The texts in backticks.
fn ticks(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

#[test]
fn the_page_names_every_limit_with_the_number_of_the_code() {
    let found = constants(&rust_sources());
    let public = |id: &str| found.get(id).is_some_and(|c| c.public);
    for id in [
        "core::items::query::MAX_LIMIT",
        "api::http::middleware::MAX_BODY_BYTES",
        "admin::features::items::pages::content::sync::DEFAULT_SIZE",
    ] {
        assert!(public(id), "{id} was not found in the code");
    }
    let wrong = faults(&read("docs/limits.md"), &found, INTERNAL);
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    assert!(INTERNAL.iter().all(|(_, why)| why.len() > 20));
}

#[test]
fn the_page_names_settings_that_are_read_and_answers_that_exist() {
    let page = read("docs/limits.md");
    let known = read_by_the_configuration(&rust_sources()).names;
    let settings = variables_in(&page)
        .into_iter()
        .filter(|name| name.starts_with("HEADLA_"));
    let unknown: Vec<String> = settings.filter(|name| !known.contains(name)).collect();
    assert!(unknown.is_empty(), "read by no code: {unknown:?}");
    let problems = read("docs/problems.md");
    let mut answers = 0;
    for text in ticks(&page).filter(|t| t.starts_with(|c: char| c.is_ascii_digit())) {
        let (status, code) = text.split_once(' ').unwrap_or((text, ""));
        let row = format!("| `{code}` | {status} |");
        assert!(problems.contains(&row), "docs/problems.md has no {text}");
        answers += 1;
    }
    assert!(answers > 20, "only {answers} answers were read");
    // Both answers always carry the header (`crates/core/src/error/wait.rs`), so no row leaves it out (issue #1768).
    for answer in ["429 TOO_MANY_ATTEMPTS", "503 TEMPORARILY_UNAVAILABLE"] {
        let named = page.matches(&format!("`{answer}`")).count();
        let full = format!("`{answer}` with `Retry-After`");
        assert_eq!(
            page.matches(&full).count(),
            named,
            "{answer} without `Retry-After`"
        );
    }
}

#[test]
fn the_readme_and_the_pages_with_the_explanations_link_to_the_page() {
    assert!(read("README.md").contains("](docs/limits.md)"));
    for page in [
        "auth-security",
        "connections",
        "email",
        "files",
        "formulas-and-rules",
        "install",
        "jobs",
        "performance",
        "queries",
        "search",
        "webhooks",
    ] {
        let text = read(&format!("docs/{page}.md"));
        assert!(text.contains("](limits.md"), "docs/{page}.md");
    }
}

/// A planted tree: the path and the text of each file.
fn tree(planted: &[(&str, &str)]) -> BTreeMap<String, Constant> {
    let owned = planted.iter().map(|(p, t)| (p.to_string(), t.to_string()));
    constants(&owned.collect::<Vec<_>>())
}

#[test]
fn the_constants_are_read_with_their_place_and_their_number() {
    let code = "pub const MAX_A: usize = 10 * 1024;\npub(crate) const B: u64 = 1 << 20;\n    const C: Duration = Duration::from_secs(60 * 60);\n\
                pub const RESET_MINUTES: u64 = 1_0;\nconst KEEP_DAYS: u32 = 2;\nconst KEEP_HOURS: u32 = 2;\nconst TTL_SECS: u64 = 7;\npub const TOKEN_TTL_MS: i64 = 15 * 60 * 1000;\nconst PAUSE_MS: u64 = 1_500;\npub const LIST: [u8; 3] = [1, 2, 3];\n\
                const WORDS: &str = \"5\";\n// const GONE: u8 = 1;\npub const fn made() -> u8 { 1 }\nlet x: *const u8 = y;\n\
                const HUGE: u64 = 1 << 64;\nconst MOST_MINUTES: u64 = 18446744073709551615;\n\
                #[cfg(test)]\nmod tests {\n    const T: u8 = 1;\n}\n";
    let found = tree(&[
        ("crates/core/src/items/mod.rs", code),
        ("crates/api/src/lib.rs", "const ONE: u8 = 1;\n"),
        ("admin/src/pages/a.rs", "pub const TWO: u8 = 2;\n"),
        ("crates/api/tests/x.rs", "pub const MAX_T: u8 = 1;\n"),
        ("crates/api/build.rs", "const MAX_BUILD: u8 = 1;\n"),
        (
            "crates/api/src/twice.rs",
            "const N: u8 = 1;\npub const N: u8 = 2;\nconst SAME: u8 = 3;\nconst SAME: u8 = 3;\n",
        ),
    ]);
    let read: Vec<(&str, bool, Option<u64>)> = found
        .iter()
        .map(|(id, c)| (id.as_str(), c.public, c.value))
        .collect();
    assert_eq!(
        read,
        [
            ("admin::pages::a::TWO", true, Some(2)),
            ("api::ONE", false, Some(1)),
            ("api::twice::N", true, None),
            ("api::twice::SAME", false, Some(3)),
            ("core::items::B", false, Some(1_048_576)),
            ("core::items::C", false, Some(3600)),
            ("core::items::HUGE", false, None),
            ("core::items::KEEP_DAYS", false, Some(172_800)),
            ("core::items::KEEP_HOURS", false, Some(7_200)),
            ("core::items::LIST", true, None),
            ("core::items::MAX_A", true, Some(10_240)),
            ("core::items::MOST_MINUTES", false, None),
            ("core::items::PAUSE_MS", false, None),
            ("core::items::RESET_MINUTES", true, Some(600)),
            ("core::items::TOKEN_TTL_MS", true, Some(900)),
            ("core::items::TTL_SECS", false, Some(7)),
            ("core::items::WORDS", false, None),
        ]
    );
}

/// The constants of the planted pages.
fn planted() -> BTreeMap<String, Constant> {
    tree(&[(
        "crates/a/src/lib.rs",
        "pub const MAX_BYTES: u64 = 2 * 1024 * 1024;\nconst WAIT: Duration = Duration::from_secs(120);\npub const MOST_OLD_DAYS: u64 = 730;\n\
         pub const OTHER: u8 = 9;\nconst MAX_OWN: u8 = 9;\nconst TEXT: &str = \"x\";\nconst KB: u64 = 3072;\nconst MB: u64 = 4_000_000;\n",
    )])
}

const HEAD: &str = "| What | Limit | Answer | In the code |\n|---|---|---|---|\n";

#[test]
fn a_page_with_the_numbers_of_the_code_has_no_fault() {
    let page = format!(
        "# Limits\n\nSee [the 3 steps of `5`](x.md#4-steps), IPv6 and Argon2id.\n\n{HEAD}| Size | 2 MiB, and 2 minutes | `413 TOO` | `a::MAX_BYTES`, `a::WAIT` |\n\
         | Age | at most 2 years (730 days) | none | `a::MOST_OLD_DAYS`, `a::MOST_OLD_DAYS` |\n\
         | Rest | 3 KiB, 4 MB, 1 minute more | none | `a::KB`, `a::MB`, `a::WAIT` |\n\nThe end.\n"
    );
    let found = faults(&page, &planted(), &[]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("3 steps"), "{found:?}");
    assert!(found[1].starts_with("Rest: the page says"), "{found:?}");
    let clean = page.replace("the 3 steps", "the steps");
    let clean = clean.replace("1 minute more", "120 seconds");
    assert_eq!(faults(&clean, &planted(), &[]), Vec::<String>::new());
}

#[test]
fn a_wrong_a_missing_and_an_unknown_number_are_found() {
    let rows = |rows: &str| format!("{HEAD}{rows}| Age | 730 days | - | `a::MOST_OLD_DAYS` |\n");
    let good = "| Size | 2 MiB | - | `a::MAX_BYTES` |\n";
    assert_eq!(faults(&rows(good), &planted(), &[]), Vec::<String>::new());
    for (row, said) in [
        (
            "| Size | 3 MiB | - | `a::MAX_BYTES` |\n",
            "Size: the page says",
        ),
        (
            "| Size | 2 MiB or 5 | - | `a::MAX_BYTES` |\n",
            "Size: the page says",
        ),
        (
            "| Size | 2x MiB | - | `a::MAX_BYTES` |\n",
            "Size: the page says",
        ),
        (
            "| Size | large | - | `a::MAX_BYTES` |\n",
            "Size: the page says",
        ),
        ("| Size | large | - | fixed |\n", "Size: the page says"),
        (
            "| Size | 2 MiB | after 5 tries | `a::MAX_BYTES` |\n",
            "a number outside",
        ),
        (
            "| Size 7 | 2 MiB | - | `a::MAX_BYTES` |\n",
            "a number outside",
        ),
        ("| `a::MAX_BYTES` |\n", "a row with too few columns"),
        (
            "| Text | 1 | - | `a::TEXT` |\n",
            "Text: a::TEXT is no constant",
        ),
        (
            "| Gone | 1 | - | `a::GONE` |\n",
            "Gone: a::GONE is no constant",
        ),
        (
            "| Other | 9 | - | `a::OTHER` |\n",
            "a::MAX_BYTES is not on the page",
        ),
        ("", "a::MAX_BYTES is not on the page"),
    ] {
        let found = faults(&rows(row), &planted(), &[]);
        assert!(
            found.iter().any(|f| f.starts_with(said)),
            "{row}: {found:?}"
        );
        assert!(!found.iter().any(|f| f.contains("MAX_OWN")), "{found:?}");
    }
    let after = format!("{}\nIn 5 days.\n", rows(good));
    assert_eq!(faults(&after, &planted(), &[]).len(), 1);
}

/// Closest test: `a_page_with_the_numbers_of_the_code_has_no_fault`, whose planted constants the other tests share.
#[test]
fn hours_days_and_years_count_as_their_seconds() {
    let code = "pub const MAX_HOURS: u64 = 12;\npub const KEEP_DAYS: u64 = 1;\npub const MOST_SECS: u64 = 365 * 24 * 3600;\n";
    let code = tree(&[("crates/a/src/lib.rs", code)]);
    let told = |limit: &str| {
        let row =
            format!("| All | {limit} | - | `a::MAX_HOURS`, `a::KEEP_DAYS`, `a::MOST_SECS` |\n");
        faults(&format!("{HEAD}{row}"), &code, &[]).len()
    };
    assert_eq!(told("12 hours, 1 day, 1 year"), 0);
    assert_eq!(told("12 seconds, 1 day, 1 year"), 1);
}

/// Closest test: `a_wrong_a_missing_and_an_unknown_number_are_found`, whose planted constants the other tests share; here each name is a
/// tree of its own.
#[test]
fn a_public_constant_is_a_limit_by_any_word_of_its_name_and_the_self_test_has_none() {
    let missing = |path: &str, declared: &str| {
        let found = tree(&[(path, &format!("{declared}: u64 = 1;\n"))]);
        faults("", &found, &[])
    };
    for name in [
        "MAX_A",
        "KEY_MAX",
        "MOST",
        "LONGEST_WAIT",
        "LARGEST_FILES",
        "POOL_WAIT",
        "BODY_LIMIT",
        "TIMEOUT",
        "SMTP_TIMEOUT",
        "RESET_MINUTES",
        "GRACE_SECS",
        "FLOW_SECONDS",
        "IDLE_HOURS",
        "KEEP_DAYS",
        "ACCESS_TOKEN_TTL_MS",
        "PAUSE_MS",
    ] {
        let said = format!("a::{name} is not on the page");
        let public = format!("pub const {name}");
        assert_eq!(missing("crates/a/src/lib.rs", &public), [said]);
        let own = format!("const {name}");
        assert_eq!(missing("crates/a/src/lib.rs", &own), Vec::<String>::new());
        let harness = missing("crates/check/src/wait.rs", &public);
        assert_eq!(harness, Vec::<String>::new());
    }
    for other in ["ALMOST", "MAXIMAL", "UNLIMITED", "DAYSHIFT", "SIZE"] {
        let found = missing("crates/a/src/lib.rs", &format!("pub const {other}"));
        assert_eq!(found, Vec::<String>::new());
    }
}

#[test]
fn the_list_of_internal_ones_holds_only_limits_that_the_page_leaves_out() {
    let page = format!("{HEAD}| Size | 2 MiB | - | `a::MAX_BYTES` |\n");
    let why = "a reason";
    assert_eq!(
        faults(&page, &planted(), &[("a::MOST_OLD_DAYS", why)]),
        Vec::<String>::new()
    );
    for stale in ["a::MAX_BYTES", "a::GONE", "a::MAX_OWN", "a::OTHER"] {
        let found = faults(
            &page,
            &planted(),
            &[("a::MOST_OLD_DAYS", why), (stale, why)],
        );
        let said = format!("{stale} does not belong on the list of internal ones");
        assert_eq!(found, [said]);
    }
}
