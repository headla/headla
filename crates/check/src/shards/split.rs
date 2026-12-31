//! Which shard runs which step (issue #1062). The steps are given out by the time they took in an earlier run, the longest first, each to the
//! shard with the least to do, so the shards end together. A shard runs its steps in the order of a whole run.
//!
//! A new step needs no line here: it runs in any shard, and without a recorded time it counts as [`UNKNOWN_MS`]. The recorded times
//! (`step-times.txt`) only decide how even the shards are; write them again from a report when the shards end far apart:
//! `jq -r '.steps[] | "\(.step) \(.ms)"' self-test.json | sort > crates/check/src/shards/step-times.txt`.

/// The steps that save project settings, which the other steps read: they stay in shard 0, with the reason. A shard has a server of its
/// own, so a setting never reaches another shard; in one shard they also run one after another, in the order they always had.
pub const PINNED: &[(&str, &str)] = &[
    ("settings", "saves the project settings through the API"),
    ("settings-page", "saves the project settings on their page"),
    (
        "appearance",
        "changes the sign-in picture and the look of the project",
    ),
    ("live-region", "saves the shortest password of the project"),
    ("time-zones", "changes the default time zone of the project"),
    (
        "time-zone-seasons",
        "changes the default time zone of the project",
    ),
    (
        "account-lock",
        "changes after how many wrong passwords an account is locked",
    ),
    (
        "limited-people-grants",
        "changes after how many wrong passwords an account is locked",
    ),
];

/// The steps that one call of `plan.rs` or `runner.rs` runs together, or that work on what the one before left: they are never split.
pub const TOGETHER: &[&[&str]] = &[
    // One loop of a person at work (`content::core_loop`); `api` and `cache` read the article that `act` made.
    &["move", "act", "hud", "api", "cache"],
    // One browser: `inputs::in_own_browser`.
    &[
        "page-size",
        "status-keys",
        "date-range",
        "typed-date",
        "pin",
    ],
    // One browser: `stable::stable`.
    &["popover", "shift", "sticky"],
    // One call: `announce::announce`.
    &["titles", "skip-link", "live-region"],
    // One call: `controls::controls`.
    &[
        "control-dropdown",
        "control-markdown",
        "control-tags",
        "control-rich-text",
        "format-badge",
        "format-relative-date",
        "field-editor",
    ],
    // The Jobs page shows the failed job and the waiting job that `queue` made and waited for.
    &["queue", "jobs"],
];

/// The time of a step that `step-times.txt` does not name: about the middle of the recorded ones.
pub const UNKNOWN_MS: u64 = 6_000;

/// How long `step` took in the run the times were recorded from.
pub fn recorded_ms(step: &str) -> u64 {
    include_str!("step-times.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(name, _)| *name == step)
        .and_then(|(_, ms)| ms.trim().parse().ok())
        .unwrap_or(UNKNOWN_MS)
}

/// The steps that must run where `step` runs, itself among them.
fn group_of(step: &'static str) -> Vec<&'static str> {
    TOGETHER
        .iter()
        .find(|group| group.contains(&step))
        .map_or_else(|| vec![step], |group| group.to_vec())
}

/// The steps of every shard, by the recorded times; `steps` are in the order they run.
pub fn split(shards: usize, steps: &[&'static str]) -> Vec<Vec<&'static str>> {
    split_by(shards, steps, recorded_ms)
}

/// [`split`] with the time of a step given by `ms`.
fn split_by(
    shards: usize,
    steps: &[&'static str],
    ms: impl Fn(&str) -> u64,
) -> Vec<Vec<&'static str>> {
    let mut units: Vec<(u64, Vec<&'static str>)> = vec![];
    for step in steps {
        if !units.iter().any(|(_, unit)| unit.contains(step)) {
            let unit: Vec<_> = group_of(step)
                .into_iter()
                .filter(|s| steps.contains(s))
                .collect();
            units.push((unit.iter().map(|s| ms(s)).sum(), unit));
        }
    }
    // The pinned ones first, whatever their time, then the longest; the sort keeps the order of a run for equal times.
    let pinned = |unit: &[&str]| PINNED.iter().any(|(name, _)| unit.contains(name));
    units.sort_by_key(|(took, unit)| (!pinned(unit), std::cmp::Reverse(*took)));
    let mut plan: Vec<(u64, Vec<&'static str>)> = vec![(0, vec![]); shards.max(1)];
    for (took, unit) in units {
        let least = (0..plan.len()).min_by_key(|k| plan[*k].0).unwrap_or(0);
        let shard = &mut plan[if pinned(&unit) { 0 } else { least }];
        shard.0 += took;
        shard.1.extend(unit);
    }
    let place = |step: &&str| steps.iter().position(|s| s == step);
    plan.into_iter()
        .map(|(_, mut shard)| {
            shard.sort_by_key(place);
            shard
        })
        .collect()
}

/// The steps named in `asked` with the ones they cannot be split from, in the order they run; an error for a name that is no step.
pub fn with_groups(asked: &[&str]) -> Result<Vec<&'static str>, String> {
    let all = crate::steps::names();
    if let Some(name) = asked.iter().find(|name| !all.contains(name)) {
        return Err(format!("there is no step named {name}"));
    }
    let wanted = |step: &&'static str| group_of(step).iter().any(|s| asked.contains(s));
    Ok(all.into_iter().filter(wanted).collect())
}

#[cfg(test)]
#[path = "split_tests.rs"]
mod tests;
