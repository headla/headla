//! Tests of the planner: no step is lost or run twice, the pinned steps are in shard 0, the steps of one group stay together, and the
//! shards end at about the same time. They run on the real list of steps with the recorded times, and on small made-up lists.

use super::*;
use std::collections::BTreeSet;

/// The time of every shard.
fn totals(plan: &[Vec<&'static str>], ms: impl Fn(&str) -> u64) -> Vec<u64> {
    plan.iter()
        .map(|shard| shard.iter().map(|s| ms(s)).sum())
        .collect()
}

#[test]
fn every_step_is_in_exactly_one_shard_and_the_pinned_ones_are_in_shard_0() {
    let all = crate::steps::names();
    for shards in 1..=4 {
        let plan = split(shards, &all);
        assert_eq!(plan.len(), shards);
        let mut given: Vec<&str> = plan.concat();
        given.sort_unstable();
        let mut wanted = all.clone();
        wanted.sort_unstable();
        assert_eq!(given, wanted, "{shards} shards");
        for (name, why) in PINNED {
            assert!(plan[0].contains(name), "{name} is not in shard 0 ({why})");
        }
    }
}

#[test]
fn the_shards_end_at_most_the_longest_step_apart() {
    let all = crate::steps::names();
    let longest = all.iter().map(|s| recorded_ms(s)).max().unwrap();
    for shards in 2..=4 {
        let totals = totals(&split(shards, &all), recorded_ms);
        let apart = totals.iter().max().unwrap() - totals.iter().min().unwrap();
        assert!(
            apart <= longest,
            "{shards} shards: {totals:?}, the longest step takes {longest}"
        );
    }
}

#[test]
fn the_longest_step_is_given_first_and_each_next_one_to_the_shard_with_the_least_to_do() {
    let ms = |s: &str| match s {
        "nine" => 9,
        "seven" => 7,
        "five" => 5,
        "four" => 4,
        _ => 1,
    };
    // 9 | 7, then 5 joins 7 (12), 4 joins 9 (13), 1 joins 12 (13).
    let plan = split_by(2, &["one", "four", "five", "seven", "nine"], ms);
    assert_eq!(plan, [vec!["four", "nine"], vec!["one", "five", "seven"]]);
}

#[test]
fn the_steps_of_one_group_are_in_one_shard_and_a_shard_keeps_the_order_of_a_run() {
    let all = crate::steps::names();
    let place = |name: &str| all.iter().position(|s| *s == name);
    for shard in split(4, &all) {
        for group in TOGETHER {
            let here = group.iter().filter(|s| shard.contains(s)).count();
            assert!(here == 0 || here == group.len(), "{group:?} is split");
        }
        assert!(shard.windows(2).all(|w| place(w[0]) < place(w[1])));
    }
}

#[test]
fn asking_for_one_step_of_a_group_asks_for_the_whole_group() {
    let whole = |list: &[&str]| with_groups(list).map(|v| v.into_iter().collect::<BTreeSet<_>>());
    assert_eq!(
        whole(&["act"]),
        Ok(BTreeSet::from(["move", "act", "hud", "api", "cache"]))
    );
    assert_eq!(whole(&["table"]), Ok(BTreeSet::from(["table"])));
    assert_eq!(
        whole(&["table", "nonsense"]),
        Err("there is no step named nonsense".into())
    );
}

#[test]
fn the_pinned_and_grouped_steps_are_real_and_a_step_without_a_recorded_time_gets_the_usual_one() {
    let all = crate::steps::names();
    for name in PINNED
        .iter()
        .map(|(n, _)| n)
        .chain(TOGETHER.iter().copied().flatten())
    {
        assert!(all.contains(name), "there is no step named {name}");
    }
    assert_eq!(recorded_ms("a-step-added-today"), UNKNOWN_MS);
    assert!(recorded_ms("twofactor") > 60_000);
}
