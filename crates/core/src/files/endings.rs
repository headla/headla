//! The endings a name may have for each type `sniff` finds (issue #1494), the usual one first. An ending that makes a system run the file, or a
//! browser open it as a page (`bat`, `html`, `svg`, `jar`), is in no list, whatever the bytes are.

/// The endings of a type; none for a type Headla does not know.
pub fn endings(content_type: &str) -> &'static [&'static str] {
    match content_type {
        "image/png" => &["png"],
        "image/jpeg" => &["jpg", "jpeg", "jfif"],
        "image/gif" => &["gif"],
        "image/webp" => &["webp"],
        "video/mp4" => &["mp4", "m4v"],
        "video/x-m4v" => &["m4v", "mp4"],
        "video/quicktime" => &["mov"],
        "video/webm" => &["webm"],
        "video/ogg" => &["ogv", "ogg"],
        "audio/ogg" => &["ogg", "oga", "opus"],
        "audio/mpeg" => &["mp3"],
        "audio/wav" => &["wav"],
        "application/pdf" => &["pdf"],
        // Office documents without macros and books are ZIP files too.
        "application/zip" => &["zip", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub"],
        "text/plain" => &["txt", "csv", "md", "log", "json"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{served_types, UNKNOWN_TYPE};

    // A new test: the closest, `documents_archives_and_text_are_known_and_other_bytes_are_not` (sniff_tests.rs), is about bytes, not names.
    #[test]
    fn every_type_a_file_is_sent_as_has_endings_and_none_that_runs() {
        for t in served_types() {
            assert_eq!(endings(t).is_empty(), t == UNKNOWN_TYPE, "{t}");
            for ending in endings(t) {
                let runs = [
                    "html", "htm", "svg", "js", "bat", "cmd", "exe", "sh", "jar", "xml",
                ];
                assert!(!runs.contains(ending), "{t}: {ending}");
            }
        }
    }
}
