//! The baseline of the duplication rule (issue #503): a planted, grown, swapped or extra copy fails it, a baseline needs its
//! total, and a copy taken away asks only for lines to be deleted and the total lowered. The repair (issue #842) fixes what a
//! union merge leaves (two totals, stale lines, lines out of order) and never adds an entry or raises the total.
//!
//! The repair command's run on the real baseline is in `duplication_repair.rs`.
//!
//! A new test file: the closest is `duplication.rs`, whose cases of the finder and the real tree already fill its 300 lines,
//! so the cases of the baseline moved here with the fixture both share (`duplication_common`).

mod duplication_common;

use duplication_common::{baseline_of, file, found, union_merge, BLOCK};
use headla_arch::duplication::{check, entries, repair, total_lines};

#[test]
fn a_planted_copy_fails_the_baseline_and_a_grown_copy_too() {
    let all = found(&[file("a.rs", BLOCK), file("b.rs", BLOCK)]);
    let err = check(&all, "total: 0 lines\n").unwrap_err();
    assert!(
        err.contains("new offenders") && err.contains("a.rs: block") && err.contains("b.rs: block"),
        "{err}"
    );
    assert!(
        err.contains("b.rs:1-10 repeats a.rs:1-10"),
        "the place is named: {err}"
    );
    let small = found(&[
        file("a.rs", &BLOCK[..BLOCK.len() - 30]),
        file("b.rs", &BLOCK[..BLOCK.len() - 30]),
    ]);
    let grown = check(&all, &baseline_of(&small)).unwrap_err();
    assert!(
        grown.contains("new offenders") && grown.contains("stale entries"),
        "{grown}"
    );
    assert!(
        grown.contains("rose from") && grown.contains("b.rs:1-10 repeats a.rs:1-10"),
        "{grown}"
    );
    // The repair (issue #842) never adds the grown copy's entry and never raises the total: the stale lines go, the total
    // stays the lower one, and the check still fails on the rise.
    let repaired = repair(&all, &baseline_of(&small));
    assert_eq!(repaired, format!("total: {} lines\n", total_lines(&small)));
    let still = check(&all, &repaired).unwrap_err();
    assert!(
        still.contains("rose from") && !still.contains("stale"),
        "{still}"
    );
    assert_eq!(check(&all, &baseline_of(&all)), Ok(()));
    // A copy removed, its entry deleted but the old total kept: the total must be lowered to the lines left.
    let kept_total = format!(
        "{}\ntotal: {} lines\n",
        entries(&small).join("\n"),
        total_lines(&all)
    );
    let err = check(&small, &kept_total).unwrap_err();
    let lines = total_lines(&small);
    assert!(
        err.contains(&format!("lower the total to {lines}")),
        "{err}"
    );
}

#[test]
fn a_copy_swapped_for_another_of_the_same_size_in_the_same_pair_fails() {
    let other = BLOCK.replace("label", "title");
    let before = found(&[file("a.rs", BLOCK), file("b.rs", BLOCK)]);
    let after = found(&[file("a.rs", &other), file("b.rs", &other)]);
    assert_eq!(total_lines(&before), total_lines(&after));
    let err = check(&after, &baseline_of(&before)).unwrap_err();
    assert!(
        err.contains("new offenders") && err.contains("b.rs:1-10 repeats a.rs:1-10"),
        "{err}"
    );
}

#[test]
fn a_third_appearance_of_a_listed_block_fails() {
    let two = found(&[file("a.rs", BLOCK), file("b.rs", BLOCK)]);
    let three = found(&[
        file("a.rs", BLOCK),
        file("b.rs", &format!("{BLOCK}\nfn gap() {{}}\n{BLOCK}")),
    ]);
    assert!(check(&three, &baseline_of(&two)).is_err());
}

#[test]
fn a_baseline_without_its_total_is_refused() {
    let all = found(&[file("a.rs", BLOCK), file("b.rs", BLOCK)]);
    let err = check(&all, &entries(&all).join("\n")).unwrap_err();
    assert!(err.contains("total"), "{err}");
    // A union merge (issue #825) keeps the total of both sides: two total lines are refused, naming the one to keep,
    // also when the last of them happens to be right.
    let lines = total_lines(&all);
    let both = format!(
        "{}\ntotal: 99 lines\ntotal: {lines} lines\n",
        entries(&all).join("\n")
    );
    let err = check(&all, &both).unwrap_err();
    assert!(
        err.contains("2 total lines") && err.contains(&format!("keep only `total: {lines} lines`")),
        "{err}"
    );
    // The repair (issue #842) keeps the one total the finder counts, never one above the lowest listed.
    assert_eq!(check(&all, &repair(&all, &both)), Ok(()));
    let low = format!(
        "{}\ntotal: 5 lines\ntotal: 99 lines\n",
        entries(&all).join("\n")
    );
    assert!(
        repair(&all, &low).ends_with("\ntotal: 5 lines\n"),
        "{}",
        repair(&all, &low)
    );
    // A text without a total keeps none: the repair never makes one up, so the check still asks for it.
    let none = repair(&all, &entries(&all).join("\n"));
    assert!(check(&all, &none).unwrap_err().contains("total"), "{none}");
}

// A new test: the closest is `a_third_appearance_of_a_listed_block_fails`, which adds a copy; this one takes one away, and
// the finder then pairs the two copies left with each other (the fault of the review of #503).
#[test]
fn taking_one_copy_of_a_three_way_block_away_asks_only_to_delete_its_line_and_lower_the_total() {
    let three = found(&[
        file("a.rs", BLOCK),
        file("b.rs", BLOCK),
        file("c.rs", BLOCK),
    ]);
    let two = found(&[
        file("a.rs", "fn other() {}\n"),
        file("b.rs", BLOCK),
        file("c.rs", BLOCK),
    ]);
    let (before, after) = (entries(&three), entries(&two));
    assert!(
        after.iter().all(|e| before.contains(e)),
        "no entry is new: {before:?} then {after:?}"
    );
    let deleted: Vec<&String> = before.iter().filter(|e| !after.contains(e)).collect();
    assert_eq!(deleted.len(), 1, "one line goes: {deleted:?}");
    assert!(deleted[0].starts_with("a.rs: "), "{deleted:?}");
    let edited = format!("{}\ntotal: {} lines\n", after.join("\n"), total_lines(&two));
    assert_eq!(check(&two, &edited), Ok(()));
}

// A new test: the closest is `the_tree_has_no_copy_beyond_its_baseline` (`duplication.rs`), which checks the whole baseline
// against the tree; this one pins the two blocks of #610 by name so the six comparison operators cannot go back to copies
// and the lines cannot return unseen.
#[test]
fn the_comparison_operators_hold_no_copied_block() {
    let text = std::fs::read_to_string(headla_arch::baseline::path("duplication"))
        .unwrap_or_else(|e| panic!("{e}"));
    let left: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("crates/db/src/query/operators/"))
        .filter(|l| l.contains("32639943") || l.contains("9b0f1caf"))
        .collect();
    assert!(left.is_empty(), "copies still listed: {left:?}");
}

// A new test, named in issue #825: the closest is `the_comparison_operators_hold_no_copied_block`, which reads the baseline
// file; this one reads `.gitattributes`, so the union merge of the baseline cannot be dropped silently, and no other
// baseline gets it (they keep the normal merge, which stops on a conflict).
#[test]
fn only_the_duplication_baseline_merges_by_keeping_both_sides() {
    let root = headla_arch::source_scan::root();
    let text = std::fs::read_to_string(root.join(".gitattributes")).unwrap_or_default();
    let union: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && l.split_whitespace().any(|a| a == "merge=union"))
        .collect();
    assert_eq!(
        union,
        ["crates/arch/baselines/duplication.txt merge=union"],
        "{text}"
    );
}

// A new test, named in issue #842: the closest is
// `taking_one_copy_of_a_three_way_block_away_asks_only_to_delete_its_line_and_lower_the_total`, which edits the baseline of one
// branch; this one needs a merge base and two branches that each took a different copy away, and the text the real
// `git merge-file --union` makes of their two baselines (issue #898).
#[test]
fn a_union_merge_of_two_branches_that_both_lowered_the_total_is_fixed_in_one_repair() {
    // One line longer than BLOCK, so the two branches lower the total by different amounts and the totals conflict.
    let other = BLOCK
        .replace("label", "title")
        .replace("    out\n}", "    out.push('.');\n    out\n}");
    let twice = format!("{BLOCK}\nfn gap() {{}}\n{BLOCK}");
    let tree = |c: &str, x: &str| {
        found(&[
            file("a.rs", BLOCK),
            file("b.rs", BLOCK),
            file("c.rs", c),
            file("x.rs", x),
            file("y.rs", &other),
            file("z.rs", &other),
        ])
    };
    let none = "fn none() {}\n";
    // Ours takes one copy out of c.rs (its line changes), theirs takes x.rs's copy away (the next line goes): two
    // neighbouring lines and both totals change, so the union keeps our side, then theirs.
    let (base, ours) = (tree(&twice, &other), tree(BLOCK, &other));
    let (theirs, merged) = (tree(&twice, none), tree(BLOCK, none));
    assert!(total_lines(&merged) < total_lines(&ours).min(total_lines(&theirs)));
    let header = |f: &[_]| format!("# header\n{}", baseline_of(f));
    let union = union_merge("898", &header(&base), &header(&ours), &header(&theirs));
    assert_eq!(union.matches("total: ").count(), 2, "both totals: {union}");
    assert!(check(&merged, &union).is_err());
    let fixed = repair(&merged, &union);
    assert_eq!(check(&merged, &fixed), Ok(()), "{union}\n{fixed}");
    assert!(fixed.starts_with("# header\n"), "{fixed}");
    let listed: Vec<&str> = fixed.lines().filter(|l| !l.starts_with('#')).collect();
    let total = format!("total: {} lines", total_lines(&merged));
    assert_eq!(
        listed.last(),
        Some(&total.as_str()),
        "one total, last: {fixed}"
    );
    let mut sorted = listed[..listed.len() - 1].to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(listed[..listed.len() - 1], sorted[..], "{fixed}");
    assert_eq!(
        repair(&merged, &fixed),
        fixed,
        "a second run changes nothing"
    );
}

// A new test, split from `a_union_merge_of_two_branches_that_both_lowered_the_total_is_fixed_in_one_repair` (the closest,
// which sets up the counts too) by issue #898: with these cases that test went past the 50-line limit for functions.
#[test]
fn the_repair_never_raises_a_count_and_moves_every_comment_to_the_top() {
    let twice = format!("{BLOCK}\nfn gap() {{}}\n{BLOCK}");
    let more = found(&[
        file("a.rs", BLOCK),
        file("b.rs", BLOCK),
        file("c.rs", &twice),
    ]);
    let once = found(&[
        file("a.rs", BLOCK),
        file("b.rs", BLOCK),
        file("c.rs", BLOCK),
    ]);
    // A count of copies in one file that went down keeps the lower count; one that went up is never written.
    let counted = repair(&once, &baseline_of(&more));
    assert!(
        counted
            .lines()
            .any(|l| l.starts_with("c.rs: block") && !l.contains("times")),
        "{counted}"
    );
    let raised = repair(&more, &baseline_of(&once));
    assert!(!raised.contains("times"), "{raised}");
    // The layout rule of the repair's module docs: comments belong above the entries, so one placed between entries or
    // after the total moves to the top, in its order.
    let listed = entries(&once);
    let lines = total_lines(&once);
    let text = format!(
        "# top\n{}\n# between\n{}\ntotal: {lines} lines\n# after\n",
        listed[0],
        listed[1..].join("\n")
    );
    let moved = repair(&once, &text);
    assert_eq!(
        moved,
        format!("# top\n# between\n# after\n{}", baseline_of(&once))
    );
}
