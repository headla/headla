//! A gap in `docs/asvs.md` names the issue that will close it (issue #1533). Once a change log entry says that this issue is done, the row
//! has to say what is true now: it is met, or it names the open issue of the part that is left.
//!
//! The closest test is `every_asvs_row_names_real_evidence_and_met_means_code_and_test`; it judges a row by itself and knows no change
//! log.

use super::{read, root, rows};
use std::collections::BTreeSet;
use std::fs;

/// The issues named in `text` as `#<number>`.
fn issues(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.split('#').skip(1).filter_map(|after| {
        let end = after.find(|c: char| !c.is_ascii_digit());
        after[..end.unwrap_or(after.len())].parse().ok()
    })
}

/// The issues that the entries of a change log are about: the first brackets of each entry that begin with an issue, as in
/// `- **What changed** (#12, #34). …` or `(issue #12)`. An issue named later in the text is only mentioned.
fn issues_of_entries(log: &str) -> BTreeSet<u32> {
    format!("\n{log}")
        .split("\n- ")
        .skip(1)
        .filter_map(|entry| {
            let entry = entry.split("\n#").next()?;
            let at = [entry.find("(#"), entry.find("(issue #")];
            entry[at.into_iter().flatten().min()?..].split(')').next()
        })
        .flat_map(issues)
        .collect()
}

/// Every issue that the change log says is done: in `CHANGELOG.md`, and in `changelog.d` (also by the number in the file name).
fn done() -> BTreeSet<u32> {
    let mut all = issues_of_entries(&read("CHANGELOG.md"));
    for entry in fs::read_dir(root().join("changelog.d")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(number) = name.split('-').next().and_then(|n| n.parse().ok()) else {
            continue;
        };
        all.insert(number);
        all.extend(issues_of_entries(
            &fs::read_to_string(entry.path()).unwrap(),
        ));
    }
    all
}

/// The rows that are not "met" and name an issue that is done.
fn stale(asvs: &str, done: &BTreeSet<u32>) -> Vec<String> {
    let mut found = vec![];
    for (id, _, status, evidence) in rows(asvs).iter().filter(|row| row.2 != "met") {
        for issue in issues(evidence).collect::<BTreeSet<_>>().intersection(done) {
            found.push(format!("{id} is \"{status}\" and names #{issue}"));
        }
    }
    found
}

#[test]
fn a_row_that_is_not_met_names_no_issue_that_is_done() {
    let done = done();
    assert!(done.len() > 300, "only {} issues are done", done.len());
    let stale = stale(&read("docs/asvs.md"), &done);
    assert!(
        stale.is_empty(),
        "a change log entry says that these issues are done, so say what is true now:\n{}",
        stale.join("\n")
    );
}

/// A test of the test: what counts as done, and which rows are stale.
#[test]
fn an_issue_is_done_by_its_own_entry_and_only_an_open_row_is_stale() {
    let log = "# Log\n\n- **One** (#12,\n  #34; V1.1.1). It leaves #56 open (#57).\n- `two`: text (at last) (#78)\n### Next (#90)\n- three #91\n\
               - **Four** (issue #101, #102). See (#103).\n- **Five** (#104). See (issue #105).\n";
    let done = issues_of_entries(log);
    assert_eq!(done, BTreeSet::from([12, 34, 78, 101, 102, 104]));
    let page = "| V1.1.1 | 1 | a | met | issue: #12 |\n| V1.1.2 | 1 | b | partly met | issue: #34, #56; note: #34 did a part |\n\
                | V1.1.3 | 3 | c | not met | note: see #78 |\n| V1.1.4 | 2 | d | not met | issue: #123 |\n";
    assert_eq!(
        stale(page, &done),
        [
            "V1.1.2 is \"partly met\" and names #34",
            "V1.1.3 is \"not met\" and names #78"
        ]
    );
}
