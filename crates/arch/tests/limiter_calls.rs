//! Limiter rule over the real tree: the signed-in proofs count and clear through `Limiter::attempt` only (issue #631). The
//! rule is shown on planted text too.

use headla_arch::limiter_calls::{
    checks_without_take, proofs_before_take, proofs_outside_attempt,
    self_test_hooks_called_elsewhere, ENGINE_FILES, PROOF_FILES, TAKE_FILES, TAKE_ORDER,
};
use headla_arch::source_scan::rust_sources;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn signed_in_proofs_go_through_attempt() {
    assert_eq!(
        proofs_outside_attempt(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_planted_direct_count_and_a_missing_file_are_found() {
    let good = "self.limiter\n    .attempt(SCOPE, ip, id, check)\n    .await?;\n";
    let sources = [
        pair(PROOF_FILES[0], good),
        pair(
            PROOF_FILES[1],
            "self.limiter.attempt(SCOPE, ip, id, check).await?;\nself.limiter.check_in(SCOPE, ip, id).await?;\n",
        ),
        pair("crates/services/src/auth/recovery.rs", "self.limiter.failed_in(RESET, ip, e).await;\n"),
    ];
    assert_eq!(
        proofs_outside_attempt(&sources),
        vec![
            format!("{}:2", PROOF_FILES[1]),
            format!("{}: missing", PROOF_FILES[2]),
        ]
    );
}

#[test]
fn secret_checks_take_their_attempt_before_the_look_up() {
    assert_eq!(checks_without_take(&rust_sources()), Vec::<String>::new());
    assert_eq!(proofs_before_take(&rust_sources()), Vec::<String>::new());
}

/// Issue #749. Closest test: `a_planted_direct_count_and_a_missing_file_are_found` above, which plants the files of the
/// `attempt` rule; the `take` rule has other files and other calls, so it gets planted text of its own.
#[test]
fn a_planted_check_then_count_and_a_file_without_take_are_found() {
    let sources = [
        pair(TAKE_FILES[0], "let held = self.limiter.take(&counter).await?;\n"),
        pair(
            TAKE_FILES[1],
            "self.limiter.take_all([a, b]).await?;\nself.limiter.check_person(PENDING, id).await?;\nself.limiter.failed_in(PENDING, ip, id).await;\n",
        ),
        pair(TAKE_FILES[2], "self.limiter.check(&ip, &who).await?;\n"),
    ];
    assert_eq!(
        checks_without_take(&sources),
        vec![
            format!("{}:2", TAKE_FILES[1]),
            format!("{}:3", TAKE_FILES[1]),
            format!("{}: no take", TAKE_FILES[2]),
            format!("{}:1", TAKE_FILES[2]),
        ]
    );
    assert_eq!(
        checks_without_take(&sources[..1]).len(),
        TAKE_FILES.len() - 1,
        "missing files"
    );
}

/// Issue #752. Closest test: `a_planted_direct_count_and_a_missing_file_are_found`, whose expected list would have to change for
/// these two cases; kept apart so each planted case names what it shows. A call without a dot (`Limiter::failed_in(&l, ..)`) is
/// still a direct count, and a proof file that never calls `.attempt(` is reported.
#[test]
fn a_planted_call_without_a_dot_and_a_file_without_attempt_are_found() {
    let good = "self.limiter.attempt(SCOPE, ip, id, check).await?;\n";
    let sources = [
        pair(PROOF_FILES[0], good),
        pair(
            PROOF_FILES[1],
            "self.limiter.attempt(SCOPE, ip, id, check).await?;\nLimiter::failed_in(&self.limiter, SCOPE, ip, id).await;\n",
        ),
        pair(PROOF_FILES[2], "let ok = verify_password(current, &hash).await;\ncheck_in(l, SCOPE, ip, id).await?;\n"),
    ];
    assert_eq!(
        proofs_outside_attempt(&sources),
        vec![
            format!("{}:2", PROOF_FILES[1]),
            format!("{}: no attempt", PROOF_FILES[2]),
            format!("{}:2", PROOF_FILES[2]),
        ]
    );
}

/// Issue #831. Closest test: `a_planted_check_then_count_and_a_file_without_take_are_found` above, which plants whole take
/// files; this rule reads one function of each file and the order in it, and two more files, so it gets planted text of its
/// own. A proof before its take, a lock check inside a taking function, a count in the engine and a missing file are found.
#[test]
fn a_planted_proof_before_its_take_and_a_count_in_the_engine_are_found() {
    let (login, pending, limiter) = (TAKE_ORDER[0].0, TAKE_ORDER[1].0, TAKE_ORDER[3].0);
    let sources = [
        pair(
            login,
            "async fn sign_in_by() {\n        let a = self.prove_and_finish(m).await;\n        let t = self.limiter.take_all(c).await?;\n    }\n",
        ),
        pair(
            pending,
            "async fn finish_pending() {\n        let g = self.limiter.take_all(c).await?;\n        let w = self.waiting(t).await;\n        let p = self.limiter.take(&person).await?;\n        self.limiter.check_person(PENDING, id).await?;\n        let o = self.pending_code(w).await;\n    }\n",
        ),
        pair(ENGINE_FILES[0], "fn fine() {}\nself.limiter.failed(&ip, who).await;\n"),
        pair(ENGINE_FILES[1], "fn fine() {}\n"),
    ];
    let mut wanted = vec![
        format!("{}:2", ENGINE_FILES[0]),
        format!("{login}:2: .prove_and_finish( before .take_all("),
        format!("{pending}:5"),
        format!("{limiter}: missing"),
    ];
    wanted.sort();
    assert_eq!(proofs_before_take(&sources), wanted);
}

#[test]
fn only_the_self_test_calls_the_limiter_hooks() {
    assert_eq!(
        self_test_hooks_called_elsewhere(&rust_sources()),
        Vec::<String>::new()
    );
}

/// Issue #852. Closest test: `a_planted_direct_count_and_a_missing_file_are_found`, which reads a fixed list of proof files;
/// this rule reads every file and lets the self-test and test code through, so it gets planted text of its own. A call in a
/// handler (with or without a dot) is found; the definition, a call in the self-test, in a `#[cfg(test)]` item, in a test-only
/// file and in a comment are not.
#[test]
fn a_planted_hook_call_in_a_handler_is_found_and_the_self_test_and_tests_pass() {
    let limiter = "crates/services/src/auth/limiter.rs";
    let sources = [
        pair(
            limiter,
            "pub async fn self_test_lift(&self) {}\npub async fn self_test_forget_address(&self) {}\n\
             #[cfg(test)]\n#[path = \"limiter_tests.rs\"]\nmod tests;\n",
        ),
        pair("crates/services/src/auth/limiter_tests.rs", "l.self_test_lift(S, ip, id).await;\n"),
        pair(
            "crates/api/src/users/handlers.rs",
            "// self_test_lift( is only named here\nl.self_test_lift(S, ip, id).await;\nLimiter::self_test_forget_address(&l, S, ip).await;\n\
             #[cfg(test)]\nfn t() { l.self_test_lift(S, ip, id); }\n",
        ),
        pair("crates/check/src/steps/auth/reauth_lift.rs", "l.self_test_lift(S, ip, id).await;\n"),
    ];
    assert_eq!(
        self_test_hooks_called_elsewhere(&sources),
        vec![
            "crates/api/src/users/handlers.rs:2",
            "crates/api/src/users/handlers.rs:3"
        ]
    );
}
