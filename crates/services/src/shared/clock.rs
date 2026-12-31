//! Dates and times on the server without a date-time crate: moments in UTC, and the moment an email says, in the
//! time zone of the person who reads it ("2026-11-25 23:00 UTC+06:30 (Asia/Yangon)", issues #109 and #1001). The offset of a zone at
//! a moment comes from the database's zone rules; the text is `headla_core::time::Zone::moment`.

use headla_core::time::Zone;
use headla_db::SettingsRepository;

/// Seconds since the Unix epoch (0 before 1970).
pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A source of the time in seconds, that a service asks instead of the wall clock, so a test can set it (issue #323).
pub(crate) type Clock = std::sync::Arc<dyn Fn() -> u64 + Send + Sync>;

/// The wall clock, as a [`Clock`].
pub(crate) fn wall() -> Clock {
    std::sync::Arc::new(now_secs)
}

/// Now as RFC 3339 in UTC (`2026-11-29T10:00:00Z`).
pub(crate) fn iso_now() -> String {
    iso_of(now_secs())
}

/// A moment as RFC 3339 in UTC (`2026-11-29T10:00:00Z`).
pub(crate) fn iso_of(secs: u64) -> String {
    headla_core::time::iso_of(i64::try_from(secs).unwrap_or(0)).replace("+00:00", "Z")
}

/// A moment for an email (issue #1001): in the time zone `person` the reader chose, else in the project's default zone, else in UTC. A
/// zone whose offset cannot be read is passed over, so an email never says a wrong time and never fails for it.
pub(crate) async fn mail_moment(
    settings: &dyn SettingsRepository,
    person: Option<&str>,
    secs: u64,
) -> String {
    let secs = i64::try_from(secs).unwrap_or(0);
    let mut zone = zone_at(settings, person, secs).await;
    if zone.is_none() {
        let project = project_zone(settings).await;
        zone = zone_at(settings, project.as_deref(), secs).await;
    }
    zone.unwrap_or_else(Zone::utc).moment(secs)
}

/// The project's default time zone; None when the project chose none or its settings cannot be read.
async fn project_zone(settings: &dyn SettingsRepository) -> Option<String> {
    match settings.get().await {
        Ok(read) => read.default_time_zone,
        Err(e) => {
            tracing::warn!(error = %e, "could not read the project's time zone for an email");
            None
        }
    }
}

/// The zone `name` with the offset the database's zone rules give for the instant `secs`; None when no zone is named or its
/// offset is not known.
async fn zone_at(settings: &dyn SettingsRepository, name: Option<&str>, secs: i64) -> Option<Zone> {
    let name = name?;
    if name == "UTC" {
        return Some(Zone::utc());
    }
    let read = settings.offset_at(secs, name).await;
    let east_minutes = read.unwrap_or_else(|e| {
        tracing::warn!(error = %e, zone = name, "could not read the offset of a time zone for an email");
        None
    })?;
    Some(Zone {
        name: name.to_string(),
        east_minutes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{logs, FakeSettings};

    /// 2023-11-14 22:13:20 UTC in an email to a person who chose `person`, in a project whose default zone is `project`.
    async fn moment(person: Option<&str>, project: Option<&str>) -> String {
        mail_moment(&FakeSettings::zoned(project), person, 1_700_000_000).await
    }

    const YANGON: &str = "2023-11-15 04:43 UTC+06:30 (Asia/Yangon)";
    const NEW_YORK: &str = "2023-11-14 17:13 UTC-05:00 (America/New_York)";
    const UTC: &str = "2023-11-14 22:13 UTC";

    #[tokio::test]
    async fn an_email_moment_is_in_the_projects_zone_when_its_offset_is_known() {
        assert_eq!(moment(None, Some("Asia/Yangon")).await, YANGON);
        assert_eq!(moment(None, Some("Mars/Base")).await, UTC, "not known");
        // Issue #1098: the offset is the one of the instant the email names, on both sides of a change of summer time, whoever
        // chose the zone.
        for (secs, clock) in [
            (1_774_745_999, "2026-03-29 01:59 UTC+01:00"),
            (1_774_746_000, "2026-03-29 03:00 UTC+02:00"),
            (1_792_888_200, "2026-10-25 02:30 UTC+02:00"),
            (1_792_891_800, "2026-10-25 02:30 UTC+01:00"),
        ] {
            let said = format!("{clock} (Europe/Berlin)");
            let berlin = Some("Europe/Berlin");
            let project = mail_moment(&FakeSettings::zoned(berlin), None, secs).await;
            assert_eq!(project, said, "the project's zone at {secs}");
            let person = mail_moment(&FakeSettings::zoned(None), berlin, secs).await;
            assert_eq!(person, said, "the person's zone at {secs}");
        }
    }

    #[tokio::test]
    async fn an_email_moment_in_utc_is_written_plainly() {
        assert_eq!(
            moment(None, Some("UTC")).await,
            UTC,
            "no offset and no zone name after a time in UTC"
        );
        assert_eq!(moment(None, None).await, UTC, "nobody chose a zone");
    }

    // The closest test is `an_email_moment_is_in_the_projects_zone_when_its_offset_is_known`, which has no person's zone; the order of
    // the two choices is a rule of its own (issue #1001).
    #[tokio::test]
    async fn the_persons_own_zone_goes_before_the_projects() {
        let project = Some("Asia/Yangon");
        assert_eq!(moment(Some("America/New_York"), project).await, NEW_YORK);
        assert_eq!(moment(Some("America/New_York"), None).await, NEW_YORK);
        assert_eq!(moment(Some("UTC"), project).await, UTC, "UTC is a choice");
        assert_eq!(
            moment(Some("Mars/Base"), project).await,
            YANGON,
            "a zone the database has no rules for is passed over"
        );
    }

    // The closest test is `an_email_moment_in_utc_is_written_plainly`, whose settings can be read and which looks at no log line; a
    // failed read says the same time but must leave a trace (issue #1098).
    #[tokio::test]
    async fn settings_that_cannot_be_read_give_utc_and_a_warning() {
        let settings = FakeSettings::unreadable();
        let (logged, _capture) = logs::capture_lines();
        let own = mail_moment(&settings, Some("Asia/Yangon"), 1_700_000_000).await;
        assert_eq!(own, YANGON, "the person's zone needs no settings");
        assert_eq!(logs::names(&logged), Vec::<String>::new());

        let said = mail_moment(&settings, None, 1_700_000_000).await;
        assert_eq!(said, UTC, "the email still goes out");
        let lines = logs::names(&logged);
        assert_eq!(lines.len(), 1, "one line for one failed read: {lines:?}");
        assert!(
            lines[0].contains("could not read the project's time zone for an email")
                && lines[0].contains("the settings do not answer"),
            "the line says what failed and why: {lines:?}"
        );
    }
}
