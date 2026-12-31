//! The format environment: what a format needs from outside to write a value for one reader, the
//! language, the time zone and the current moment. It is looked up once and handed to every format, so
//! a format never asks the clock or the browser itself and a test can fix all three.

use crate::time::{epoch_of, Stamp, Zone};

/// The language, the time zone and "now" of the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatEnv {
    /// A language tag such as `en-GB`.
    pub locale: String,
    pub zone: Zone,
    /// The current moment in UTC.
    pub now: Stamp,
}

impl FormatEnv {
    /// A fixed environment: `en-GB`, UTC, and 2026-01-01 00:00:00 (for tests and outside a browser).
    pub fn fixed() -> FormatEnv {
        FormatEnv {
            locale: "en-GB".into(),
            zone: Zone::utc(),
            now: Stamp {
                year: 2026,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
            },
        }
    }

    /// "Now" in seconds since 1970.
    pub fn now_secs(&self) -> i64 {
        epoch_of(&self.now).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixed_environment_is_english_utc_at_new_year() {
        let env = FormatEnv::fixed();
        assert_eq!((env.locale.as_str(), env.zone.east_minutes), ("en-GB", 0));
        assert_eq!(env.now_secs(), 1_767_225_600);
    }
}
