//! ASVS 5.0.0 requirements of the admin that were true by design and are now held by a test (issue #87).
//! Each test reads the source of the admin (and its assets) and fails when the property stops being
//! true: so a change that breaks it is seen at once, not at the next code review.

#[path = "../../arch/src/source_scan.rs"]
mod source_scan;

use source_scan::{admin_sources, files, root, with};
use std::fs;

/// V6.2.7: paste, browser password helpers and password managers are allowed. A password field takes
/// `current-password` or `new-password` (never `off`), the sign-in email says `username`, and no part
/// of the sign-in or the password fields cancels a paste.
#[test]
fn password_managers_and_paste_work_on_every_password_field() {
    let sources = admin_sources();
    let component = &files("admin/src/components/inputs/password_input", &["rs"]);
    let text: String = component.iter().map(|(_, t)| t.as_str()).collect();
    assert!(
        text.contains("autocomplete: \"{props.autocomplete}\""),
        "the field takes its autocomplete from the caller"
    );
    assert!(
        text.contains("\"current-password\".to_string()"),
        "the default is current-password"
    );
    assert!(
        !text.contains("autocomplete: \"off\""),
        "a password field never turns autocomplete off"
    );
    let login = files("admin/src/features/auth/methods/password", &["rs"]);
    assert!(
        login
            .iter()
            .any(|(_, t)| t.contains("autocomplete: \"username\"")),
        "the email field is the username"
    );
    for (path, text) in &sources {
        for (n, line) in text.lines().enumerate() {
            if line.contains("r#type: \"password\"") {
                assert!(
                    !line.contains("autocomplete: \"off\""),
                    "{path}:{}: a password field with autocomplete off",
                    n + 1
                );
            }
        }
    }
}

/// V6.2.7, the other half: nothing in the sign-in or password code stops a paste or a copy.
#[test]
fn nothing_in_the_sign_in_or_the_password_fields_stops_a_paste() {
    let sources = admin_sources();
    let guarded: Vec<_> = sources
        .iter()
        .filter(|(p, _)| {
            p.contains("password_input")
                || p.contains("pages/login")
                || p.contains("methods/password")
                || p.contains("set_password")
        })
        .collect();
    assert!(
        guarded.len() >= 3,
        "the search found the sign-in and password code"
    );
    for (path, text) in guarded {
        assert!(!text.contains("onpaste"), "{path} handles paste");
        assert!(
            !text.contains("oncopy") && !text.contains("oncut"),
            "{path} handles copy or cut"
        );
    }
}

/// V6.2.10: a password stays valid until it is compromised or changed. Nothing in the schema or the
/// code gives a password an age, an expiry or a "must change" flag.
#[test]
fn nothing_gives_a_password_an_age_or_an_expiry() {
    let migration =
        fs::read_to_string(root().join("migrations/0001_initial.sql")).unwrap_or_default();
    let users_table: String = migration
        .split("CREATE TABLE headla_users")
        .nth(1)
        .and_then(|rest| rest.split(");").next())
        .unwrap_or_default()
        .to_string();
    assert!(
        users_table.contains("password_hash"),
        "the search found the users table"
    );
    for word in [
        "expire",
        "expiry",
        "password_changed",
        "password_age",
        "must_change",
        "rotate",
        "valid_until",
    ] {
        assert!(
            !users_table.to_lowercase().contains(word),
            "headla_users has {word}"
        );
    }
    let core = files("crates/core/src", &["rs"]);
    let services = files("crates/services/src", &["rs"]);
    for (path, text) in core.iter().chain(services.iter()) {
        let lower = text.to_lowercase();
        for word in [
            "password_expire",
            "password_expiry",
            "password_age",
            "must_change_password",
            "force_password_change",
        ] {
            assert!(!lower.contains(word), "{path} has {word}");
        }
    }
}

/// V1.2.1 and V3.2.2: text is shown with safe rendering. The admin's framework escapes text; HTML is
/// set from a string in exactly three places: the icons (bundled SVG paths), the QR code the server
/// draws, and the editor of the rich text control, which is given HTML only after the sanitiser of the
/// core has run over it (the server sanitised it when it was written, too).
#[test]
fn inner_html_is_set_in_three_places_only() {
    let sources = admin_sources();
    let mut places = with(&sources, "dangerous_inner_html");
    places.sort();
    assert_eq!(
        places,
        [
            "admin/src/components/icons/lucide/icon.rs",
            "admin/src/features/users/pages/account/two_factor/setup.rs"
        ],
        "a new place that sets HTML needs a review and a line here"
    );
    for forbidden in [
        "innerHTML",
        "insert_adjacent_html",
        "document.write",
        ".outerHTML",
    ] {
        assert!(
            with(&sources, forbidden).is_empty(),
            "{forbidden} is used: {:?}",
            with(&sources, forbidden)
        );
    }
    // The icons are SVG data in the source: no script, no event handler, no link that runs code.
    for (path, text) in files("admin/src/components/icons/lucide", &["rs"]) {
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("<script")
                && !lower.contains("javascript:")
                && !lower.contains("foreignobject"),
            "{path}"
        );
        assert!(
            !lower.contains(" onload=")
                && !lower.contains(" onerror=")
                && !lower.contains(" onclick="),
            "{path}"
        );
    }
}

/// The third place: the rich text area sets inner HTML (one function of the platform layer, `editing::set_html`), and every call of
/// it passes what the sanitiser of the core returned.
#[test]
fn the_rich_text_editor_gets_only_sanitised_html() {
    let sources = admin_sources();
    assert_eq!(
        with(&sources, "set_inner_html"),
        ["admin/src/platform/editing.rs"],
        "the platform function of the rich text area is the one place that sets inner HTML"
    );
    let callers = with(&sources, "editing::set_html(");
    assert_eq!(
        callers,
        ["admin/src/presentation/controls/rich_text/editor.rs"],
        "the rich text editor is the one caller of the function that sets inner HTML"
    );
    let rich_text = sources
        .iter()
        .find(|(p, _)| p == &callers[0])
        .map(|(_, t)| t.clone())
        .unwrap_or_default();
    assert!(
        rich_text.contains("editing::set_html(&mount_id, &headla_core::sanitize_html("),
        "the HTML the rich text editor is given goes through the sanitiser first"
    );
}

/// V15.3.6: the script that runs before the first paint reads two objects from local storage. It takes known words and checked names out
/// of them and writes nothing back into an object under a name it has read, which is how a prototype would be polluted.
#[test]
fn the_script_before_the_first_paint_writes_no_name_it_read_into_an_object() {
    let script = fs::read_to_string(root().join("admin/assets/theme-init.js")).unwrap_or_default();
    let code: String = script
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(code.matches("JSON.parse(").count(), 2, "what it reads");
    // `object[name] = …`, and the same with `+=`, `||=`, `??=` and the like; a comparison is no write.
    for after in code.split(']').skip(1).map(str::trim_start) {
        let operator = after.trim_start_matches(['+', '-', '*', '/', '%', '&', '|', '^', '?']);
        assert!(
            !operator.starts_with('=') || operator.starts_with("=="),
            "theme-init.js writes under a computed name: ]{}",
            after.lines().next().unwrap_or_default()
        );
    }
    for write in [
        "Object.",
        "Reflect.",
        "...",
        "__proto__",
        "prototype",
        "for (",
        "eval",
    ] {
        assert!(!code.contains(write), "theme-init.js uses {write}");
    }
}
