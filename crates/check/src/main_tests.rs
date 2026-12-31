//! Tests of the command line: which mode each option picks.

use super::*;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn self_test_is_the_core_loop_and_a_file_alone_or_full_self_test_is_the_whole_suite() {
    let mode = |list: &[&str]| parse(args(list)).map(|(m, _)| m);
    assert!(
        matches!(mode(&["--self-test", "a.json"]), Ok(Mode::CoreLoop(p)) if p.as_os_str() == "a.json")
    );
    assert!(
        matches!(mode(&["--full-self-test", "b.json"]), Ok(Mode::SelfTest(p)) if p.as_os_str() == "b.json")
    );
    assert!(matches!(mode(&["c.json"]), Ok(Mode::SelfTest(p)) if p.as_os_str() == "c.json"));
    assert!(matches!(mode(&[]), Ok(Mode::SelfTest(_))));
}

#[test]
fn the_other_modes_and_a_url_are_still_read() {
    let (mode, url) = parse(args(&["--url", "http://x", "--screenshots", "d"]))
        .unwrap_or((Mode::SelfTest("x".into()), None));
    assert!(matches!(mode, Mode::Batch(p) if p.as_os_str() == "d"));
    assert_eq!(url.as_deref(), Some("http://x"));
    assert!(matches!(
        parse(args(&["--compare", "a", "b"])),
        Ok((Mode::Compare(..), _))
    ));
    assert!(parse(args(&["--compare", "a"])).is_err());
    assert!(parse(args(&["--nonsense"])).is_err());
}

/// The closest test, `the_other_modes_and_a_url_are_still_read`, calls `parse`, which never sees `--shards` and `--only`: they are taken
/// out of the line before it (issue #1104).
#[test]
fn shards_and_only_are_options_of_the_full_self_test_alone() {
    let read = |line: &str| {
        let line = line.split_whitespace().map(String::from).collect();
        command(line, 12).map(|(_, _, pick)| pick)
    };
    let table = || Ok(shards::Pick::Only(vec!["table"]));
    assert_eq!(read("--only table"), table());
    assert_eq!(read("--only table --full-self-test a.json"), table());
    assert_eq!(read("a.json --shards 2"), Ok(shards::Pick::Shards(2)));
    for mode in [
        "--self-test a.json",
        "--screenshot a.png",
        "--screenshots d",
        "--gallery-shots d",
        "--phone",
        "--bench b.json",
        "--compare a b",
    ] {
        assert!(read(mode).is_ok(), "{mode}");
        for option in ["--only table", "--shards 1", "--shards 4"] {
            let name = option.split(' ').next().unwrap_or_default();
            let refused = Err(format!("{name} is an option of the full self-test alone"));
            assert_eq!(read(&format!("{option} {mode}")), refused, "{mode}");
            assert_eq!(read(&format!("{mode} {option}")), refused, "{mode}");
        }
    }
}
