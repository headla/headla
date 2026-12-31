//! The note under a date and time of the item form (issue #109, reviews 2 and 3): the zone the boxes are typed in and where the
//! person's zone comes from (their profile, the project's default or their browser). When the boxes hold a moment, the note says it
//! with its month's name ("2 Sep 2026 at 09:00"), so a day typed as numbers (09/02/2026) is never read as another day. The boxes are
//! typed in UTC, the zone the value is stored in; when the person's zone is another, the note says the moment in both. The button that
//! opens the account page, where the zone is changed, stands in the row of Now and Clear ([`ChangeZone`]).

use crate::app::state::{AppState, ZoneSource};
use crate::components::lucide::Lucide;
use crate::features::users;
use crate::i18n::{isolate, names, t, zone};
use crate::router::Route;
use dioxus::prelude::*;

/// The moment the form text `value` (`2026-09-02T09:00`, typed in UTC) stands for, in the zone `name`, with its month's name and no
/// zone ("2 Sep 2026 at 09:00"); None when the boxes hold no whole moment.
fn moment_in(value: &str, name: &str) -> Option<String> {
    let iso = format!("{}:00Z", value.get(..16)?);
    let (wall, _) = crate::platform::time::local_clock(&iso, name)?;
    Some(t!(
        "common-date-at-time",
        date = names::day(&wall),
        time = wall.english_clock()
    ))
}

/// Where the person's zone comes from, in words.
fn source_words(source: ZoneSource) -> String {
    match source {
        ZoneSource::Profile => t!("shared-dates-zone-from-profile"),
        ZoneSource::Project => t!("shared-dates-zone-from-project"),
        ZoneSource::Browser => t!("shared-dates-zone-from-browser"),
    }
}

/// The words of the note for the form text `value`, the person's zone `own` (`UTC`, `Asia/Yangon`) and where it comes from.
pub fn zone_line(value: &str, own: &str, source: ZoneSource) -> String {
    let source = source_words(source);
    let typed = moment_in(value, "UTC");
    match (own == "UTC", typed) {
        (true, Some(moment)) => t!(
            "shared-dates-zone-same-set",
            moment = moment,
            source = source
        ),
        (true, None) => t!("shared-dates-zone-same", source = source),
        (false, Some(moment)) => t!(
            "shared-dates-zone-other-set",
            moment = moment,
            source = source,
            own = moment_in(value, own).unwrap_or_default(),
            zone = isolate(&zone::label(own))
        ),
        (false, None) => t!(
            "shared-dates-zone-other",
            zone = isolate(&zone::label(own)),
            source = source
        ),
    }
}

/// The note: one block of words under the boxes.
#[component]
pub fn OwnZone(testid: String, value: String) -> Element {
    let st = use_context::<AppState>();
    let (_, source) = st.zone_source();
    let said = zone_line(&value, &zone::zone_name(), source);
    rsx! {
        span { class: "zone-own", "data-testid": "{testid}-zone", "{said}" }
    }
}

/// Change time zone: a button with a globe, after Now and Clear, that opens the account page where the person's zone is set (review 3
/// of issue #109: a plain line of blue words did not read as a control).
#[component]
pub fn ChangeZone(testid: String) -> Element {
    let st = use_context::<AppState>();
    let account = Route::Users(users::Route::Account);
    rsx! {
        a { href: "/admin/account", class: "btn btn-default zone-own-link", "data-testid": "{testid}-change-zone",
            onclick: move |e| {
                e.prevent_default();
                st.navigate(account.clone());
            },
            Lucide { name: "globe", size: 16 }
            span { {t!("shared-dates-change-zone")} }
        }
    }
}

#[cfg(test)]
mod tests {
    // New: the closest test, `a_read_only_field_shows_what_is_in_the_form_now` in `read_value.rs`, reads a saved moment as a cell;
    // this is the note under the boxes of an editable one, which names the zones the boxes and the lists use.
    use super::*;

    #[test]
    fn the_note_says_the_zone_once_with_its_source_and_the_moment_in_words() {
        assert_eq!(
            zone_line("", "UTC", ZoneSource::Browser),
            "Times are in UTC (from your browser)."
        );
        assert_eq!(
            zone_line("2026-09-02T09:00", "UTC", ZoneSource::Profile),
            "Times are in UTC (from your profile). This is 2 Sep 2026 at 09:00.",
            "a day typed as numbers is said with its month's name"
        );
        assert_eq!(
            zone_line("", "UTC", ZoneSource::Project),
            "Times are in UTC (the project's default)."
        );
        // Outside a browser every zone reads as UTC; in the browser Yangon reads "Yangon (UTC+06:30)" and its own clock.
        assert_eq!(
            zone_line("", "Asia/Yangon", ZoneSource::Project),
            "Times are typed in UTC. Your time zone (the project's default) is Yangon (UTC)."
        );
        assert_eq!(
            zone_line("2026-09-02T09:00", "Asia/Yangon", ZoneSource::Profile),
            "Times are typed in UTC. This is 2 Sep 2026 at 09:00 UTC, or 2 Sep 2026 at 09:00 in your time zone (from your profile), Yangon (UTC)."
        );
        assert_eq!(
            zone_line("09/02/2026", "UTC", ZoneSource::Browser),
            "Times are in UTC (from your browser).",
            "text that is not a moment is not said as one"
        );
        for line in [
            zone_line("", "Asia/Yangon", ZoneSource::Browser),
            zone_line("", "UTC", ZoneSource::Project),
        ] {
            assert!(!line.contains('/'), "no zone id with its slash: {line}");
        }
    }
}
