//! The copy finder on token ids, with the exact copies it returns. The closest tests are
//! `a_block_copied_into_another_file_is_found_with_its_lines` and `a_copy_inside_one_file_is_found` in
//! `crates/arch/tests/duplication.rs`; they cannot be extended because they see the finder only through `find`, with its
//! 50-token window and line limit, so a window one token short at the end of a file or a first appearance a few tokens too
//! long is hidden by the line numbers, and that file is at its 300-line limit. The finder is private to this module, so its
//! exact spans can be checked only here.

use super::{copies, Found, Span, MAX_PLACES};

fn span(file: usize, start: usize, len: usize) -> Span {
    Span { file, start, len }
}

fn found(first: Span, copy: Span) -> Found {
    Found { first, copy }
}

#[test]
fn a_copy_in_the_last_window_of_each_file_is_found_once() {
    // Each file is no longer than one window plus one token: only the last window of each holds the block.
    let all = copies(&[vec![1, 2, 3], vec![9, 1, 2, 3]], 3, |_| true);
    assert_eq!(all, vec![found(span(0, 0, 3), span(1, 1, 3))]);
}

#[test]
fn a_first_appearance_in_the_same_file_stops_where_its_copy_starts() {
    // One other token, then ten equal ones. The first appearance starts at token 1, so the copy at token 4 may follow it
    // for 3 tokens only (4 - 1), and the next copy at token 7 for 4 tokens, to the end of the file.
    let ids = [vec![9], vec![1; 10]].concat();
    let all = copies(&[ids], 3, |_| true);
    assert_eq!(
        all,
        vec![
            found(span(0, 1, 3), span(0, 4, 3)),
            found(span(0, 1, 4), span(0, 7, 4)),
        ]
    );
}

/// Issue #731: only the first [`MAX_PLACES`] places of a window are kept. A new test: the closest is
/// `a_window_repeated_many_times_is_matched_in_bounded_time`, which lets every copy through and so cannot see which places
/// were kept; this one lets through only copies of one chosen place.
#[test]
fn only_the_first_max_places_places_of_a_window_are_kept() {
    // MAX_PLACES + 2 files of the same one token: the files 0 to MAX_PLACES - 1 are kept, file MAX_PLACES is not.
    let files = vec![vec![7]; MAX_PLACES + 2];
    let of = |file: usize| copies(&files, 1, move |f| f.first.file == file);
    let last_kept = of(MAX_PLACES - 1);
    assert_eq!(
        last_kept.len(),
        2,
        "the last kept place is copied by both later files"
    );
    assert!(last_kept
        .iter()
        .all(|f| f.first == span(MAX_PLACES - 1, 0, 1)));
    assert_eq!(
        of(MAX_PLACES),
        vec![],
        "the place after the cap is not kept"
    );
}

/// Issue #731: a window repeated in many places is matched in bounded time, not by scanning every earlier place from each
/// one. A new test: the closest is `a_copy_in_the_last_window_of_each_file_is_found_once`, which has two files, while this
/// case needs thousands of repeats and a watchdog that turns a run that takes too long into a failure.
#[test]
fn a_window_repeated_many_times_is_matched_in_bounded_time() {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let files: Vec<Vec<u32>> = vec![(0..60).collect(); 50_000];
    let (done, finished) = channel();
    std::thread::spawn(move || {
        done.send(copies(&files, 50, |_| true)).ok();
    });
    match finished.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(all) => {
            assert_eq!(all.len(), 49_999);
            assert!(all.iter().all(|f| f.copy.len == 60 && f.copy.start == 0));
            assert_eq!(all[5].first, span(0, 0, 60), "the first place wins a tie");
        }
        Err(RecvTimeoutError::Disconnected) => panic!("the finder stopped with a panic"),
        Err(RecvTimeoutError::Timeout) => {
            eprintln!(
                "the finder did not finish 50 000 repeats in 20 s: it scans every earlier place"
            );
            std::process::exit(101);
        }
    }
}
