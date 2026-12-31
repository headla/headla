//! The time zone of the admin (issue #109): the zone the person chose, else the project's default, else the browser's. The person's
//! zone is saved with the account, so it follows them to every browser; the project's default is a public setting, read at sign-in
//! and again when the settings page saves it. A change is shown at once: every time on the screen is drawn again.

use super::choices::Change;
use super::AppState;
use crate::features::settings::api as settings_api;
use crate::i18n::zone;
use dioxus::prelude::*;
use std::cell::RefCell;

thread_local! {
    /// The project's default zone, as last read (None: each browser's own).
    static PROJECT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The project's default zone, as last read (None: each browser's own).
pub fn project_zone() -> Option<String> {
    PROJECT.with(|p| p.borrow().clone())
}

/// Keep the project's default zone as a read of the settings gave it; a failed read keeps the last one known, so the times do not
/// fall back to the browser's zone for a moment (review 2 of issue #109).
pub fn keep_project_zone(read: Result<Option<String>, String>) {
    if let Ok(default) = read {
        PROJECT.with(|p| *p.borrow_mut() = default);
    }
}

/// Write times in the zone `own` (the person's), else the project's default, else the browser's.
pub fn follow_zone_of(own: Option<&str>) {
    zone::set_zone(zone::pick(own, project_zone().as_deref()));
}

/// Forget the person's zone and the project's default (at sign-out), so the next person on this browser never sees their times in
/// the zone of the one before.
pub fn forget_zones() {
    PROJECT.with(|p| *p.borrow_mut() = None);
    zone::set_zone(None);
}

/// Where the zone times are shown in comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZoneSource {
    /// The zone the person chose on the account page.
    Profile,
    /// The project's default (the person chose none).
    Project,
    /// The browser's own (no zone anywhere).
    Browser,
}

impl AppState {
    /// Write times in the zone of the signed-in person, else the project's default, else the browser's.
    pub fn follow_zone(self) {
        let own = self
            .me
            .peek()
            .as_ref()
            .and_then(|m| m.preferences.time_zone.clone());
        follow_zone_of(own.as_deref());
    }

    /// The zone times are shown in, in words with its offset ("Asia/Yangon (UTC+06:30)"), and where it comes from.
    pub fn zone_source(self) -> (String, ZoneSource) {
        let own = self
            .me
            .peek()
            .as_ref()
            .and_then(|m| m.preferences.time_zone.clone());
        let key = match (own, project_zone()) {
            (Some(_), _) => ZoneSource::Profile,
            (None, Some(_)) => ZoneSource::Project,
            (None, None) => ZoneSource::Browser,
        };
        (zone::label(&zone::zone_name()), key)
    }

    /// The project's default zone changed (or was read): keep it and follow it where the person chose none.
    pub fn follow_project_zone(self, default: Option<String>) {
        PROJECT.with(|p| *p.borrow_mut() = default);
        self.follow_zone();
    }

    /// Read the project's default zone (a public setting) and keep it; a failed read keeps the one known. The caller follows it.
    pub async fn read_project_zone() {
        keep_project_zone(settings_api::default_time_zone().await);
    }

    /// Choose a zone (None: the project's default, else the browser's): shown at once, saved with the account through the tracker (the
    /// last choice wins; a refusal is said and the zone the account holds comes back, issue #1243).
    pub fn choose_zone(self, chosen: Option<String>) {
        self.choose(Change::Zone(chosen));
    }
}

#[cfg(test)]
mod tests {
    // New: no test of the admin's zone state exists; the closest, `the_own_zone_wins_then_the_project_then_the_browser` in
    // `i18n/zone.rs`, picks a zone from given values, not what a read of the project's settings or a sign-out leaves.
    use super::*;

    #[test]
    fn a_failed_read_keeps_the_last_known_default_and_signing_out_forgets_both_zones() {
        keep_project_zone(Ok(Some("Europe/Berlin".into())));
        keep_project_zone(Err("offline".into()));
        assert_eq!(
            project_zone().as_deref(),
            Some("Europe/Berlin"),
            "a failed read is not a default of none"
        );
        zone::set_zone(Some("Asia/Yangon".into()));
        forget_zones();
        assert_eq!(project_zone(), None);
        assert_eq!(
            zone::zone_name(),
            "UTC",
            "the next person starts in the browser's zone (UTC outside a browser)"
        );
    }

    #[test]
    fn the_zone_of_a_person_is_chosen_before_the_screen_shows_them() {
        keep_project_zone(Ok(Some("Europe/Berlin".into())));
        follow_zone_of(None);
        assert_eq!(zone::zone_name(), "Europe/Berlin");
        follow_zone_of(Some("Asia/Yangon"));
        assert_eq!(zone::zone_name(), "Asia/Yangon");
        forget_zones();
    }
}
