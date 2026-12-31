//! Limiter rules.
//!
//! 1. Issue #631: the proofs a signed-in person gives (two-factor setup, turning it off and new recovery codes,
//!    re-authentication, the current password) count and clear their wrong tries only through `Limiter::attempt`. A file of
//!    those flows that calls `check_in` or `failed_in` itself could count a wrong answer and never clear it on a right one.
//! 2. Issue #749: the checks of a secret sent by someone not signed in yet (a refresh token, a sign-in, the code of a waiting
//!    sign-in) count their attempt with `Limiter::take` (or `take_all`) before the secret is looked at. A file that reads a
//!    lock first and counts the failure later lets a burst of requests all pass the lock before any of them is counted.
//! 3. Issue #831: in each function of [`TAKE_ORDER`] the take comes before the first call of the proof, and the function
//!    reads no lock and counts no failure apart; the sign-in engine files ([`ENGINE_FILES`]) do neither anywhere. The
//!    look-ups of `renewal/gate.rs` are methods of the gate, which `renewal_gate` builds only from its taken attempt. A
//!    request that looks no secret up at all may read the lock with `refuse_while_locked`, which counts nothing.
//! 4. Issue #852: the self-test hooks of the limiter ([`SELF_TEST_HOOKS`]) lift locks that no request may lift. Only the
//!    self-test (`crates/check/`) and test code call them, so no request handler can start to.

use crate::gated_code::{production, scanned, test_only};

/// The files of the signed-in proofs.
pub const PROOF_FILES: [&str; 3] = [
    "crates/services/src/auth/twofactor/mod.rs",
    "crates/services/src/auth/reauth.rs",
    "crates/services/src/auth/change.rs",
];

/// The limiter calls those files may not make themselves, with or without a dot before them (`Limiter::failed_in(&l, ..)`
/// counts too, issue #752).
const DIRECT: [&str; 2] = ["check_in(", "failed_in("];

/// The files that check a secret of someone not signed in yet.
pub const TAKE_FILES: [&str; 3] = [
    "crates/services/src/auth/renewal/gate.rs",
    "crates/services/src/auth/providers/pending.rs",
    "crates/services/src/auth/login.rs",
];

/// The calls that read a lock or count a failure apart from the attempt: none of them may be in a take file.
const APART: [&str; 7] = [
    ".check(",
    ".check_in(",
    ".check_address(",
    ".check_person(",
    ".failed(",
    ".failed_in(",
    ".failed_address(",
];

/// `path:line` of every line in `wanted` of the `sources` that makes one of the `banned` calls, and every file that is
/// missing or makes none of the `needed` calls (a moved file must not pass the rule by going unread).
fn scan(
    sources: &[(String, String)],
    wanted: &[&str],
    needed: (&[&str], &str),
    banned: &[&str],
) -> Vec<String> {
    let mut found = Vec::new();
    for wanted in wanted {
        let Some((_, text)) = sources.iter().find(|(path, _)| path == wanted) else {
            found.push(format!("{wanted}: missing"));
            continue;
        };
        if !needed.0.is_empty() && !needed.0.iter().any(|call| text.contains(call)) {
            found.push(format!("{wanted}: {}", needed.1));
        }
        for (i, line) in text.lines().enumerate() {
            if banned.iter().any(|call| line.contains(call)) {
                found.push(format!("{wanted}:{}", i + 1));
            }
        }
    }
    found
}

/// `path:line` of every direct `check_in` or `failed_in` call in a proof file, and every proof file that is missing or
/// does not call `attempt`.
pub fn proofs_outside_attempt(sources: &[(String, String)]) -> Vec<String> {
    scan(
        sources,
        &PROOF_FILES,
        (&[".attempt("], "no attempt"),
        &DIRECT,
    )
}

/// `path:line` of every lock check or failure count apart from the attempt in a take file, and every take file that is
/// missing or does not call `take` (with a counter) or `take_all`, so `iter().take(n)` does not count.
pub fn checks_without_take(sources: &[(String, String)]) -> Vec<String> {
    scan(
        sources,
        &TAKE_FILES,
        (&[".take(&", ".take_all("], "no take"),
        &APART,
    )
}

/// The functions that take their attempt before the proof: the file, the start of the function, the take, and the first
/// call of the proof.
pub const TAKE_ORDER: [(&str, &str, &str, &str); 4] = [
    (
        "crates/services/src/auth/login.rs",
        "fn sign_in_by(",
        ".take_all(",
        ".prove_and_finish(",
    ),
    (
        "crates/services/src/auth/providers/pending.rs",
        "fn finish_pending(",
        ".take_all(",
        ".waiting(",
    ),
    (
        "crates/services/src/auth/providers/pending.rs",
        "fn finish_pending(",
        ".take(&",
        ".pending_code(",
    ),
    (
        "crates/services/src/auth/limiter.rs",
        "fn attempt<",
        ".take_all(",
        "proof.await",
    ),
];

/// The sign-in engine: its rejections count through the attempts `sign_in_by` took, or take their own.
pub const ENGINE_FILES: [&str; 2] = [
    "crates/services/src/auth/engine.rs",
    "crates/services/src/auth/mod.rs",
];

/// `path:line` of every proof that comes before its take in a function of [`TAKE_ORDER`], of every lock check or failure
/// count apart in those functions and in the [`ENGINE_FILES`], and every file or function that is missing. Sorted.
pub fn proofs_before_take(sources: &[(String, String)]) -> Vec<String> {
    let mut found = scan(sources, &ENGINE_FILES, (&[], ""), &APART);
    for (path, function, take, proof) in TAKE_ORDER {
        found.extend(order_in(sources, (path, function), (take, proof)));
    }
    found.sort();
    found.dedup();
    found
}

/// The findings of one function of [`TAKE_ORDER`]: its body runs from `function` to the end of the method.
fn order_in(
    sources: &[(String, String)],
    (path, function): (&str, &str),
    (take, proof): (&str, &str),
) -> Vec<String> {
    let Some((_, text)) = sources.iter().find(|(p, _)| p == path) else {
        return vec![format!("{path}: missing")];
    };
    let Some(start) = text.find(function) else {
        return vec![format!("{path}: no {function}")];
    };
    let end = text[start..]
        .find("\n    }\n")
        .map_or(text.len(), |e| start + e);
    let body = &text[start..end];
    let line_of = |at: usize| text[..start + at].matches('\n').count() + 1;
    let mut found = Vec::new();
    match (body.find(take), body.find(proof)) {
        (Some(t), Some(p)) if t < p => {}
        (_, Some(p)) => found.push(format!("{path}:{}: {proof} before {take}", line_of(p))),
        (_, None) => found.push(format!("{path}: {function} has no {proof}")),
    }
    for (i, line) in body.lines().enumerate() {
        if APART.iter().any(|call| line.contains(call)) {
            found.push(format!("{path}:{}", line_of(0) + i));
        }
    }
    found
}

/// The limiter methods only the self-test may call (written without the dot, so `Limiter::self_test_lift(&l, ..)` counts too).
pub const SELF_TEST_HOOKS: [&str; 2] = ["self_test_lift(", "self_test_forget_address("];

/// The folder of the self-test, where the hooks may be called.
const SELF_TEST_HOME: &str = "crates/check/";

/// `path:line` of every call of a self-test hook outside the self-test and outside test code (an item under `#[cfg(test)]`,
/// a test-only file, an integration test). The definitions of the hooks (`fn self_test_lift(`) are not calls.
pub fn self_test_hooks_called_elsewhere(sources: &[(String, String)]) -> Vec<String> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| !p.starts_with(SELF_TEST_HOME) && scanned(p, &tests, &[]))
    {
        for (i, line) in production(text).lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let call = SELF_TEST_HOOKS
                .iter()
                .any(|hook| code.contains(hook) && !code.contains(&format!("fn {hook}")));
            if call {
                found.push(format!("{path}:{}", i + 1));
            }
        }
    }
    found
}

/// Closest test: `a_planted_proof_before_its_take_and_a_count_in_the_engine_are_found` in `tests/limiter_calls.rs`. It
/// goes through [`TAKE_ORDER`], whose takes and proofs never start at the same place, so it cannot show that the take
/// must come strictly before the proof; `order_in` is private, so this case is checked here.
#[cfg(test)]
mod tests {
    use super::order_in;

    #[test]
    fn a_take_that_is_itself_the_proof_is_not_before_it() {
        let path = "crates/services/src/auth/login.rs";
        let text = "fn f() {\n        self.limiter.take(&proof).await?;\n    }\n";
        let sources = [(path.to_string(), text.to_string())];
        assert_eq!(
            order_in(&sources, (path, "fn f("), (".take(&", ".take(&proof")),
            vec![format!("{path}:2: .take(&proof before .take(&")]
        );
    }
}
