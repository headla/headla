//! Tests of `--shards` and `--only`: what a command line asks for, and what it leaves for the other options.

use super::*;

fn take(line: &str, cores: usize) -> (Result<Pick, String>, String) {
    let mut args: Vec<String> = line.split_whitespace().map(String::from).collect();
    let pick = Pick::take(&mut args, cores);
    (pick, args.join(" "))
}

#[test]
fn the_cores_say_how_many_shards_there_are_at_most_four_and_one_on_a_small_machine() {
    let shards = |cores| take("a.json", cores).0;
    assert_eq!(shards(1), Ok(Pick::Shards(1)));
    assert_eq!(shards(4), Ok(Pick::Shards(1)));
    assert_eq!(shards(8), Ok(Pick::Shards(2)));
    assert_eq!(shards(12), Ok(Pick::Shards(4)));
    assert_eq!(shards(64), Ok(Pick::Shards(4)));
    assert_eq!(take("--shards 4", 1).0, Ok(Pick::Shards(4)));
}

#[test]
fn a_number_of_shards_is_taken_out_of_the_line_wherever_it_stands() {
    assert_eq!(
        take("--shards 3 --full-self-test a.json", 12),
        (Ok(Pick::Shards(3)), "--full-self-test a.json".into())
    );
    assert_eq!(
        take("a.json --shards 1", 12),
        (Ok(Pick::Shards(1)), "a.json".into())
    );
    for wrong in [
        "--shards",
        "--shards 0",
        "--shards many",
        "--shards 2 --only table",
        "--shards 5",
        "--shards 17",
    ] {
        assert!(take(wrong, 12).0.is_err(), "{wrong}");
    }
}

#[test]
fn a_running_server_is_tested_in_one_shard() {
    let url = "--url http://127.0.0.1:8800 a.json";
    assert_eq!(take(url, 12), (Ok(Pick::Shards(1)), url.into()));
    assert!(take(&format!("{url} --shards 2"), 12).0.is_err());
    assert_eq!(
        take(&format!("{url} --shards 1"), 12).0,
        Ok(Pick::Shards(1))
    );
    // A step that needs the server in the process never runs there, so a run that names one is refused instead of leaving it out.
    for steps in ["storage", "table,storage"] {
        let (refused, _) = take(&format!("{url} --only {steps}"), 12);
        assert_eq!(
            refused,
            Err("--only storage needs the in-process server, not --url".into())
        );
    }
    let (remote, _) = take(&format!("{url} --only table"), 12);
    assert_eq!(remote, Ok(Pick::Only(vec!["table"])));
}

#[test]
fn only_the_named_steps_run_with_the_ones_they_cannot_be_split_from() {
    let (pick, rest) = take("--only table,skip-link a.json", 12);
    assert_eq!(
        pick,
        Ok(Pick::Only(vec![
            "table",
            "titles",
            "skip-link",
            "live-region"
        ]))
    );
    assert_eq!(rest, "a.json");
    let left = pick.map(|p| p.left_out()).unwrap_or_default();
    assert_eq!(left.len() + 4, crate::steps::names().len());
    assert!(!left.contains(&"table") && left.contains(&"user"));
    assert_eq!(Pick::Shards(1).left_out(), Vec::<&str>::new());
    assert!(take("--only nonsense", 12).0.is_err());
}
