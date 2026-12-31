//! A time zone as the reader has it: its name (`Europe/Berlin`) and its offset east of UTC in minutes.
//! The zone is looked up once (profile, project, browser) and passed on in a `FormatEnv`. The offset belongs to one instant: a zone
//! with summer time has another offset in July than in January, so a time is written with the offset its own instant had
//! (`Zone::at`), never with today's (issue #109).

use super::stamp::{epoch_of, iso_with_offset, offset_text, stamp_of, Stamp};

/// A time zone: the name and the offset east of UTC at the moment it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub name: String,
    pub east_minutes: i32,
}

impl Zone {
    /// UTC.
    pub fn utc() -> Zone {
        Zone {
            name: "UTC".into(),
            east_minutes: 0,
        }
    }

    /// The zone `name` at the instant `instant` (UTC), whose clock in that zone read `wall`: the offset is the distance between the
    /// two. None when a stamp is not a day.
    pub fn at(name: &str, instant: &Stamp, wall: &Stamp) -> Option<Zone> {
        let east = (epoch_of(wall)? - epoch_of(instant)?) / 60;
        Some(Zone {
            name: name.to_string(),
            east_minutes: i32::try_from(east).ok()?,
        })
    }

    /// What the clock of this zone reads at `secs` seconds since 1970, when the zone has the offset of that instant.
    pub fn clock(&self, secs: i64) -> Stamp {
        stamp_of(secs + i64::from(self.east_minutes) * 60)
    }

    /// The instant `secs` (seconds since 1970) written for a person who reads it outside the admin, such as in an email: the day and
    /// the clock of this zone, then the offset and the name of the zone, "2026-11-25 23:00 UTC+06:30 (Asia/Yangon)"; "2026-11-25
    /// 16:30 UTC" in UTC (issue #1001).
    pub fn moment(&self, secs: i64) -> String {
        let t = self.clock(secs);
        let wall = format!(
            "{:04}-{:02}-{:02} {} {}",
            t.year,
            t.month,
            t.day,
            t.english_clock(),
            self.short()
        );
        if self.name == "UTC" {
            return wall;
        }
        format!("{wall} ({})", self.name)
    }

    /// The full time for a tooltip, ISO 8601 with the offset and the zone's name: "2026-03-29T03:30:00+02:00 Europe/Berlin".
    pub fn stamp_text(&self, wall: &Stamp) -> String {
        format!("{} {}", iso_with_offset(wall, self.east_minutes), self.name)
    }

    /// The short name written after a clock when the browser cannot name the zone: "UTC" for UTC, else the offset ("UTC+06:30").
    pub fn short(&self) -> String {
        if self.east_minutes == 0 && self.name == "UTC" {
            return self.name.clone();
        }
        format!("UTC{}", offset_text(self.east_minutes))
    }

    /// The note under a field: "Asia/Yangon (UTC+06:30)".
    pub fn label(&self) -> String {
        format!("{} (UTC{})", self.name, offset_text(self.east_minutes))
    }
}

#[cfg(test)]
#[path = "zone_tests.rs"]
mod tests;
