//! No personal choice of the admin is saved outside the save tracker (issue #1243), over the real tree and on planted text. Closest
//! test: `limiter_calls.rs`, which holds the signed-in proofs to one call in the same way for other files; this rule has its own
//! folder and call, so it gets its own planted text.

use headla_arch::direct_saves::{direct_saves, TRACKER};
use headla_arch::source_scan::rust_sources;

#[test]
fn the_state_saves_a_personal_choice_only_through_the_tracker() {
    let found = direct_saves(&rust_sources());
    assert!(
        found.is_empty(),
        "go through `AppState::choose` (admin/src/app/state/choices): {found:#?}"
    );
}

#[test]
fn a_planted_direct_save_is_found_and_the_tracker_and_tests_are_not() {
    let at = |path: &str, text: &str| (path.to_string(), text.to_string());
    let direct = "fn a() {\n    let saved = users_api::save_time_zone(st, None).await;\n}\n";
    let sources = [
        at("admin/src/app/state/zone.rs", direct),
        at("admin/src/app/state/language.rs", "// users_api::save_language is only named here\nfn b() {}\n"),
        at(TRACKER, direct),
        at(
            "admin/src/app/state/names.rs",
            "fn c() {}\n#[cfg(test)]\nmod tests {\n    fn t() { users_api::save_reading(st, &b); }\n}\n",
        ),
        at("admin/src/features/users/pages/x.rs", direct),
    ];
    assert_eq!(
        direct_saves(&sources),
        vec!["admin/src/app/state/zone.rs:2".to_string()]
    );
}
