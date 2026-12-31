//! The names of the time zones (issue #109): the zones a person can choose, and the old names the IANA time zone database keeps as
//! links (its `backward` file), each read as the zone it links to. A browser that says `Asia/Rangoon` is shown and stored as
//! `Asia/Yangon`, so one zone has one name everywhere. The list is `crates/core/data/time-zones.txt`.

/// The names, one per line: a zone people choose, `~name` (a zone that is valid but not offered) or `old>new` (a link).
const NAMES: &str = include_str!("../../data/time-zones.txt");

/// The lines of the list that name something (no comments, no blank lines).
fn lines() -> impl Iterator<Item = &'static str> {
    NAMES
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// The one name of the zone `name` stands for: the zone itself, or the zone an old name links to. None when it names no zone.
pub fn canonical(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return None;
    }
    lines().find_map(|line| match line.split_once('>') {
        Some((old, new)) => (old == name).then_some(new),
        None => (line.trim_start_matches('~') == name).then(|| line.trim_start_matches('~')),
    })
}

/// The zone a person can choose that `name` stands for (an old name read as the zone it links to); None for a made-up name and for a
/// valid zone that is not offered (`Etc/GMT-14`, `CST6CDT`, `GMT`), so a saved zone is always a choice of the selects.
pub fn offered_canonical(name: &str) -> Option<&'static str> {
    canonical(name).filter(|zone| lines().any(|line| line == *zone))
}

/// The zones a person can choose, in the order of their names.
pub fn offered() -> Vec<&'static str> {
    lines()
        .filter(|l| !l.starts_with('~') && !l.contains('>'))
        .collect()
}

#[cfg(test)]
#[path = "zones_tests.rs"]
mod tests;
