//! Tests of the names of files: cleaned for keeping, cut to a title, and written for a download header.

use super::*;

#[test]
fn a_name_loses_its_path_and_the_characters_that_mean_something() {
    assert_eq!(clean_name("holiday.png"), "holiday.png");
    assert_eq!(clean_name("../../etc/passwd"), "passwd");
    assert_eq!(clean_name("C:\\Users\\Public\\cat.png"), "cat.png");
    assert_eq!(clean_name("a\"b<c>d|e?f*g.txt"), "abcdefg.txt");
    assert_eq!(clean_name("bell\u{7}\r\nname.txt"), "bellname.txt");
    assert_eq!(clean_name(".hidden"), "hidden");
    assert_eq!(
        clean_name("evil\u{202e}gnp.exe"),
        "evilgnp.exe",
        "no right-to-left override"
    );
}

#[test]
fn a_name_that_is_nothing_is_a_file_and_a_long_one_is_cut() {
    for none in ["", "   ", "/", "..", ". .", "\"\"", "\u{7}"] {
        assert_eq!(clean_name(none), "file", "{none:?}");
    }
    assert_eq!(clean_name(&"a".repeat(500)).chars().count(), MOST);
}

#[test]
fn a_title_is_the_name_without_its_ending() {
    assert_eq!(title_of("holiday.photo.png"), "holiday.photo");
    assert_eq!(title_of("README"), "README");
    assert_eq!(title_of(".gitignore"), ".gitignore");
    assert_eq!(title_of("archive.tar.longending"), "archive.tar.longending");
}

#[test]
fn a_download_name_is_safe_in_a_header_and_exact_for_the_browser() {
    let d = disposition(false, "naïve \"quote\"; x.png");
    assert!(d.starts_with("attachment; filename=\"na_ve quote x.png\"; filename*=UTF-8''na%C3%AFve%20%22quote%22%3B%20x.png"), "{d}");
    assert!(!d.contains('\n') && !d.contains('\r'));
    assert!(disposition(true, "a.png").starts_with("inline; "));
}

// Two new tests: the closest, `a_name_loses_its_path_and_the_characters_that_mean_something`, is about `clean_name`, which knows no type.
#[test]
fn a_name_ends_with_an_ending_of_the_type_its_bytes_have() {
    let named = |raw: &str, content_type: &str| fitting_name(raw, &[content_type]);
    for (raw, content_type, wanted) in [
        ("x.bat", "text/plain", "x.bat.txt"),
        ("invoice.png.bat", "text/plain", "invoice.png.bat.txt"),
        ("x.html", "image/png", "x.html.png"),
        ("README", "text/plain", "README.txt"),
        ("png", "image/png", "png.png"),
        ("photo.JPG", "image/jpeg", "photo.JPG"),
        ("photo.jpeg", "image/jpeg", "photo.jpeg"),
        ("notes.md", "text/plain", "notes.md"),
        ("letter.docx", "application/zip", "letter.docx"),
        ("app.jar", "application/zip", "app.jar.zip"),
        ("", "application/pdf", "file.pdf"),
        ("../../x.exe", "application/pdf", "x.exe.pdf"),
        // Windows leaves out the dots and spaces at the end of a name, so what stands before them is the ending.
        ("x.bat. .", "text/plain", "x.bat.txt"),
        ("photo.png.", "image/png", "photo.png"),
    ] {
        assert_eq!(named(raw, content_type), wanted, "{raw:?} {content_type}");
        assert_eq!(named(wanted, content_type), wanted, "nothing to add twice");
    }
    let long = named(&format!("{}.bat", "é".repeat(MOST)), "text/plain");
    assert_eq!(long.chars().count(), MOST);
    assert!(long.ends_with("é.txt"), "{long}");
}

#[test]
fn a_type_without_endings_gives_way_to_the_next_and_the_last_ending_is_one_nobody_opens() {
    let unknown = crate::files::UNKNOWN_TYPE;
    let photo = fitting_name("photo.jpg", &[unknown, "image/jpeg"]);
    assert_eq!(photo, "photo.jpg");
    assert_eq!(
        fitting_name("x.txt", &["image/png", "text/plain"]),
        "x.txt.png"
    );
    for none in [&[][..], &[unknown], &["text/x-later"]] {
        assert_eq!(fitting_name("x.exe", none), "x.exe.bin", "{none:?}");
    }
}
