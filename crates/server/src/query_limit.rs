//! The time limit of a request's database queries from the environment (`HEADLA_QUERY_SECONDS`, issue #1491). A value that cannot be
//! read stops the start with a message, so a typo never silently turns the limit off.

use headla_db::REQUEST_LIMIT;
use std::time::Duration;

/// The longest limit: a day. PostgreSQL reads 0 as "no limit", so 0 is refused.
const MOST_SECONDS: u64 = 86_400;

/// `HEADLA_QUERY_SECONDS`: empty keeps the default, a whole number of seconds sets the limit.
pub fn from_text(value: &str) -> Result<Duration, String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(REQUEST_LIMIT);
    }
    v.parse::<u64>()
        .ok()
        .filter(|seconds| (1..=MOST_SECONDS).contains(seconds))
        .map(Duration::from_secs)
        .ok_or_else(|| {
            format!("HEADLA_QUERY_SECONDS must be a whole number of seconds from 1 to {MOST_SECONDS}, not \"{v}\"")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest tests, those of `edge.rs`, are about limits where 0 means "off"; here 0 is refused.
    #[test]
    fn the_limit_is_30_seconds_or_the_whole_number_given() {
        for (text, seconds) in [("", 30), (" ", 30), ("1", 1), (" 5 ", 5), ("86400", 86_400)] {
            assert_eq!(from_text(text), Ok(Duration::from_secs(seconds)), "{text}");
        }
    }

    #[test]
    fn a_value_that_cannot_be_read_names_the_variable_and_the_value() {
        for bad in ["soon", "0", "-1", "1.5", "30s", "86401"] {
            let why = from_text(bad).unwrap_err();
            assert!(
                why.contains("HEADLA_QUERY_SECONDS") && why.contains(&format!("\"{bad}\"")),
                "{why}"
            );
        }
    }
}
