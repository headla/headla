//! The size of a file in words a person reads: `132 B`, `4.5 KB`, `2.1 MB`.

use crate::i18n::t;

/// `bytes` as bytes, KB, MB or GB, with one decimal from KB on (a decimal point that the language of the page does not change; the unit is text).
pub fn human(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    let (kb, mb, gb) = (1024.0, 1024.0 * 1024.0, 1024.0 * 1024.0 * 1024.0);
    if b < kb {
        t!("files-size-bytes", n = bytes.max(0))
    } else if b < mb {
        t!("files-size-kb", n = format!("{:.1}", b / kb))
    } else if b < gb {
        t!("files-size-mb", n = format!("{:.1}", b / mb))
    } else {
        t!("files-size-gb", n = format!("{:.1}", b / gb))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_written_in_the_unit_that_fits() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(132), "132 B");
        assert_eq!(human(1024), "1.0 KB");
        assert_eq!(human(4608), "4.5 KB");
        assert_eq!(human(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(human(-5), "0 B");
    }
}
