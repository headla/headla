//! Tests of the zone names. New: no test reads zone names yet; the closest, `a_zone_is_labelled_with_its_name_and_offset` in
//! `zone.rs`, labels a zone it is given and never looks a name up.

use super::*;

#[test]
fn an_old_name_of_the_backward_file_is_read_as_the_zone_it_links_to() {
    // Chromium reports the legacy alias `Asia/Rangoon` (issue #109).
    assert_eq!(canonical("Asia/Rangoon"), Some("Asia/Yangon"));
    assert_eq!(canonical("Europe/Kiev"), Some("Europe/Kyiv"));
    assert_eq!(canonical("US/Eastern"), Some("America/New_York"));
    assert_eq!(canonical("Etc/UTC"), Some("UTC"));
    assert_eq!(canonical("Etc/Zulu"), Some("UTC"));
}

#[test]
fn a_zone_people_choose_keeps_its_name_and_a_made_up_name_is_none() {
    for name in [
        "Asia/Yangon",
        "Europe/Berlin",
        "Europe/Amsterdam",
        "America/Argentina/Buenos_Aires",
        "UTC",
        "Etc/GMT-14",
    ] {
        assert_eq!(canonical(name), Some(name));
    }
    for bad in [
        "",
        "Mars/Olympus_Mons",
        "asia/yangon",
        "Asia/Yangon ",
        "~Etc/GMT",
        "Asia/Rangoon>Asia/Yangon",
        "# The names",
        "Factory",
    ] {
        assert_eq!(canonical(bad), None, "{bad:?}");
    }
}

#[test]
fn the_offered_zones_are_sorted_names_without_old_ones() {
    let all = offered();
    assert!(all.len() > 400, "{}", all.len());
    assert!(all.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
    for name in ["Asia/Yangon", "Europe/Berlin", "UTC", "America/New_York"] {
        assert!(all.contains(&name), "{name}");
    }
    for old in ["Asia/Rangoon", "US/Eastern", "Etc/UTC", "Etc/GMT-14"] {
        assert!(!all.contains(&old), "{old}");
    }
    assert!(all.iter().all(|n| canonical(n) == Some(*n)));
}
