//! A check that could do only a part of its work says so, and keeps the faults it found (issue #1586).
//!
//! The closest test is `a_check_that_cannot_run_fails_and_opens_no_issue_for_itself`; it plants a check that finds nothing at all, and its
//! file is near the size limit.

use super::{advisories, file, project, OFFLINE, SMALLVEC, WARNING, YANKED};

/// What cargo deny 0.22.0 writes when it cannot read the index of the registry, so no withdrawn version is found (`diags.rs`): for the
/// whole index an error, for one crate only a warning.
const NO_INDEX: &str = r#"{"fields":{"code":"index-cache-load-failure","graphs":[],"message":"failed to load index cache","severity":"error"},"type":"diagnostic"}"#;
const NO_CRATE: &str = r#"{"fields":{"code":"index-failure","graphs":[{"Krate":{"name":"atty","version":"0.2.14"}}],"message":"unable to check for yanked crates","severity":"warning"},"type":"diagnostic"}"#;

#[test]
fn a_check_that_finds_a_fault_and_cannot_finish_keeps_the_fault_and_says_so() {
    let unfinished = [
        (NO_INDEX, "failed to load index cache"),
        (NO_CRATE, "unable to check for yanked crates"),
        (OFFLINE, "failed to fetch the database"),
    ];
    for (error, words) in unfinished {
        let main = format!("{SMALLVEC}\n{error}\n");
        let dir = project("unfinished", &[("v0.10.0", YANKED)], &main);
        let (code, said) = advisories(&dir, "check");
        assert_eq!(code, 2, "{words}: {said}");
        assert!(said.contains(words), "{said}");
        let main = "main: the check could not finish; found: RUSTSEC-2021-0003\n";
        assert!(said.contains(main), "{said}");
        assert!(said.contains("v0.10.0: futures-util 0.3.30\n"), "{said}");
        assert_eq!(advisories(&dir, "report").0, 0);
        assert_eq!(file(&dir, "issues").lines().count(), 2, "both faults");
    }
}

#[test]
fn a_check_that_finds_nothing_and_cannot_finish_fails() {
    for error in [NO_INDEX, NO_CRATE, OFFLINE] {
        let dir = project("unfinished-clean", &[], &format!("{WARNING}\n{error}\n"));
        let (code, said) = advisories(&dir, "check");
        assert_eq!(code, 2, "{said}");
        assert!(
            said.contains("main: the check could not finish\n"),
            "{said}"
        );
    }
}

/// A run that is killed part-way ends with a code of its own; the faults it had written are kept.
#[test]
fn a_run_that_is_killed_after_a_fault_is_not_taken_for_a_whole_one() {
    let dir = project("killed", &[], SMALLVEC);
    let killed = "#!/bin/sh\ncat \"$(dirname \"$4\")/said\" >&2\nkill -9 $$\n";
    super::write(&dir, &[("bin/cargo", killed)]);
    let (code, said) = advisories(&dir, "check");
    assert_eq!(code, 2, "{said}");
    assert!(said.contains("found: RUSTSEC-2021-0003"), "{said}");
}
