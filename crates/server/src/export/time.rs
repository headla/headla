//! The time of an exported security event: RFC 3339, UTC, with microseconds, like the log.

use std::time::{SystemTime, UNIX_EPOCH};

pub use headla_core::time::rfc3339;

/// Now, as [`rfc3339`].
pub fn now_rfc3339() -> String {
    rfc3339(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_micros()),
    )
}

/// Now in Unix seconds.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_as_utc_with_microseconds() {
        // The cases of the format itself are the core's (`headla_core::time` stamp tests); here the export's own clock.
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000000Z");
        let now = now_rfc3339();
        assert_eq!((now.len(), now.ends_with('Z')), (27, true), "{now}");
        assert!(now.as_str() > "2026-01-01T00:00:00.000000Z", "{now}");
        assert!(now_secs() > 1_767_225_600, "after 1 January 2026");
    }
}
