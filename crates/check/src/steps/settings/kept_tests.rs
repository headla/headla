//! What [`kept`](super::kept) writes back and how it reports. A new test file: the closest tests are the `with_restore` tests of
//! `driver/phone.rs` (the window size, private to the driver) and `the_lock_settings_found_are_the_ones_put_back` of
//! `steps/auth/account_lock.rs` (two fixed lock fields); neither covers any setting a step changes, so neither can be extended.

use super::{changed_back, joined, read_of, reopened};
use super::sites::unkept_saves;
use serde_json::json;

#[test]
fn only_the_settings_the_step_changed_are_written_back_as_they_were_found() {
    let before = json!({"project_name": "Shop", "default_language": "en", "password_min_length": 15, "signin_image_url": null});
    let now = json!({"project_name": "Shop", "default_language": "ar", "password_min_length": 20, "signin_image_url": "/a.svg"});
    assert_eq!(
        changed_back(&before, &now),
        Some(json!({"default_language": "en", "password_min_length": 15, "signin_image_url": null}))
    );
}

#[test]
fn nothing_is_sent_when_nothing_changed_or_the_settings_were_never_read() {
    let same = json!({"project_name": "Shop", "password_min_length": 15});
    assert_eq!(changed_back(&same, &same), None);
    assert_eq!(changed_back(&json!(null), &same), None);
}

#[test]
fn a_setting_missing_after_the_step_is_written_back_too() {
    let before = json!({"password_min_length": 15});
    assert_eq!(changed_back(&before, &json!({})), Some(before.clone()));
}

#[test]
fn the_step_fault_is_kept_and_a_failed_put_back_is_never_silent() {
    let both = joined::<()>(Err("timed out".into()), Err("500".into()));
    assert_eq!(both, Err("timed out; the settings could not be put back either: 500".into()));
    let passed = joined(Ok("done"), Err("500".into()));
    assert_eq!(passed, Err("the settings could not be put back: 500".into()));
    assert_eq!(joined(Ok("done"), Ok(())), Ok("done"));
    assert_eq!(joined::<()>(Err("cut".into()), Ok(())), Err("cut".into()));
}

// Review of issue #446: a failed sign-in or reading of the settings reached the report only as "the settings were not read", so
// the reason was lost. This extends `nothing_is_sent_when_nothing_changed_or_the_settings_were_never_read` above, which covers what
// is put back after such a failure, to what the report says about it.

#[test]
fn a_failed_reading_says_the_status_and_text_of_the_answer() {
    let found = json!({"password_min_length": 15});
    assert_eq!(read_of("read the settings", 200, Some(&found), ""), Ok(found.clone()));
    assert_eq!(
        read_of("read the settings", 403, None, " {\"errors\":[\"no\"]}\n"),
        Err("could not read the settings: 403 {\"errors\":[\"no\"]}".into())
    );
    assert_eq!(
        read_of("sign in as the administrator", 200, None, "{}"),
        Err("could not sign in as the administrator: 200 {}".into()),
        "an answer without the value is a failure too"
    );
    let long = read_of("read the settings", 500, None, &"x".repeat(1000)).unwrap_err();
    assert!(long.len() < 300, "a long answer is cut: {} characters", long.len());
}

// Review of issue #463: `kept` put the settings back through the API only, and a step that failed after saving Arabic or after
// signing out left the admin browser that way for the next step. The two tests below extend the `joined` test above to the
// browser: the page is opened again only when the step failed, the fault says where it failed, and a failed reopening is said.

#[tokio::test]
async fn the_admin_page_is_opened_again_only_after_a_failed_step() {
    let opened = std::cell::Cell::new(0);
    let reopen = || async {
        opened.set(opened.get() + 1);
        Ok(())
    };
    assert_eq!(reopened(Ok("done"), "/admin/settings".into(), reopen).await, Ok("done"));
    assert_eq!(opened.get(), 0);
    let failed = reopened::<(), _>(Err("timed out".into()), "/admin/settings".into(), reopen).await;
    assert_eq!(failed, Err("timed out (at /admin/settings)".into()));
    assert_eq!(opened.get(), 1);
}

#[tokio::test]
async fn a_page_that_cannot_be_opened_again_is_never_silent() {
    let reopen = || async { Err("\"[data-testid=app-header]\" did not appear".to_string()) };
    let failed = reopened::<(), _>(Err("timed out".into()), "/admin/login".into(), reopen).await;
    assert_eq!(
        failed,
        Err("timed out (at /admin/login); the admin page could not be opened again: \"[data-testid=app-header]\" did not appear".into())
    );
}

/// Save call sites that put the settings back on their own, as (step file, function, reason).
const OWN_PUT_BACK: [(&str, &str, &str); 1] = [(
    "auth/account_lock.rs",
    "set_lock",
    "its caller reads the two lock settings first and writes them back however it ends (review of issue #412)",
)];

// The fixture tests below are new: the closest test is `every_step_that_saves_project_settings_puts_them_back_through_kept`,
// which reads the real step files, so it cannot hold a save that is left outside `kept` on purpose.

#[test]
fn a_second_save_beside_a_kept_one_is_found() {
    let text = "async fn run(t: &T) {\n    kept::kept(t, async { a.click(\"[data-testid=project-save]\").await }).await;\n    a.click(\"[data-testid=project-save]\").await;\n}\n";
    let files = [("x.rs".to_string(), text.to_string())];
    assert_eq!(unkept_saves(&files, &[]), vec!["x.rs:3 in run".to_string()]);
}

#[test]
fn a_save_in_a_helper_is_kept_only_when_every_call_of_the_helper_is() {
    let helper = "async fn save_it(a: &A) { a.click(\"[data-testid=project-save]\").await; }\n";
    let kept = format!("{helper}async fn run(t: &T) {{ kept::kept(t, async {{ save_it(a).await; inner(a).await }}).await; }}\nasync fn inner(a: &A) {{ save_it(a).await }}\n");
    assert!(unkept_saves(&[("k.rs".into(), kept.clone())], &[]).is_empty());
    let leaked = format!("{kept}async fn other(a: &A) {{ save_it(a).await }}\n");
    assert_eq!(unkept_saves(&[("k.rs".into(), leaked)], &[]), vec!["k.rs:1 in save_it".to_string()]);
    let never_called = "async fn lone() { t.call(Request::new(\"PATCH\", \"/settings\")).await; }\n";
    assert_eq!(unkept_saves(&[("n.rs".into(), never_called.into())], &[]), vec!["n.rs:1 in lone".to_string()]);
}

#[test]
fn a_named_function_that_puts_back_on_its_own_is_let_through_and_no_other() {
    let text = "async fn set_lock() { kept::save(t, a, b).await }\nasync fn more() { kept::save(t, a, b).await }\n";
    let files = [("auth/account_lock.rs".to_string(), text.to_string())];
    assert_eq!(unkept_saves(&files, &OWN_PUT_BACK), vec!["auth/account_lock.rs:2 in more".to_string()]);
}

#[test]
fn a_save_that_rustfmt_split_over_lines_is_found() {
    let text = "async fn lone(t: &T) {\n    t.call(\n        Request::new(\n            \"PATCH\",\n            \"/settings\",\n        )\n        .token(Some(a)),\n    )\n    .await;\n}\n";
    let files = [("s.rs".to_string(), text.to_string())];
    assert_eq!(unkept_saves(&files, &[]), vec!["s.rs:4 in lone".to_string()]);
}

#[test]
fn a_save_inside_the_browser_keeping_call_is_kept() {
    let text = "async fn run(t: &T) {\n    kept::kept_page(t, a, async { a.click(\"[data-testid=project-save]\").await }).await;\n}\n";
    assert!(unkept_saves(&[("p.rs".into(), text.into())], &[]).is_empty());
}

/// Every step file under `src/steps`, as (path from there, text).
fn step_files(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            step_files(&path, root, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/"));
            out.push((name.unwrap_or_default(), std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// The step files under `src/steps` that are not test files, as (path from there, text); it fails when they are not found.
pub(crate) fn step_sources() -> Vec<(String, String)> {
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("src/steps");
    let mut files = vec![];
    step_files(&root, &root, &mut files);
    assert!(files.len() > 50, "the step files were not found under {root:?}");
    files.retain(|(name, _)| !name.ends_with("_tests.rs"));
    files
}

#[test]
fn every_step_that_saves_project_settings_puts_them_back_through_kept() {
    let mut files = step_sources();
    files.retain(|(name, _)| name != "settings/kept.rs");
    let unkept = unkept_saves(&files, &OWN_PUT_BACK);
    assert!(unkept.is_empty(), "these save calls are not reached through `kept::kept`: {unkept:?}");
}
