//! Tests of how a title and a value of an activity entry read: names set apart in a right-to-left title, switches and lists in words (issue
//! #1740). Beside `details_tests.rs`, which would pass 300 lines with them.

use super::*;
use serde_json::json;

/// The fields of an entry from a JSON object.
fn fields(v: Value) -> Option<Fields> {
    v.as_object().cloned()
}

// Closest test: `the_panel_names_who_which_item_when_to_the_second_and_from_where`, whose title is English; only a language written from right
// to left needs the names set apart (issue #1740).
#[test]
fn an_arabic_title_sets_the_name_and_the_id_apart_from_its_words() {
    crate::i18n::set_language("ar");
    let item = item_in_title("ويب هوك", "#962d72fe", "962d72fe-1111");
    let number = item_in_title("مقالات", "7", "7");
    let title = entry_title("Ana", "create", &item);
    let (plain, signed_in) = (
        entry_title("Ana", "create", ""),
        entry_title("Ana", "login", ""),
    );
    let when = dates::exact_text(
        "24 نوفمبر 2026",
        "09:30:15",
        &headla_core::time::Zone::utc(),
    );
    crate::i18n::set_language("en");
    assert_eq!(item, "ويب هوك \u{2068}#962d72fe\u{2069}");
    assert_eq!(number, "مقالات \u{2068}#7\u{2069}");
    assert_eq!(
        title,
        format!("\u{2068}Ana\u{2069}: أُنشئ (\u{2068}{item}\u{2069})")
    );
    assert_eq!(plain, "\u{2068}Ana\u{2069}: أُنشئ");
    assert_eq!(signed_in, "سجّل \u{2068}Ana\u{2069} الدخول");
    assert_eq!(when, "24 نوفمبر 2026، 09:30:15 UTC", "the comma is Arabic");
}

// Closest test: `values_are_shown_plainly`, which tests a value without its field; the change is what the panel writes (issue #1740).
#[test]
fn a_switch_and_a_list_read_as_words_in_a_change() {
    let c = changes_of(
        &fields(json!({"on": true, "tags": ["a", "b"], "deep": [["x"]]})),
        &fields(json!({"on": false, "tags": [1, true], "deep": [{"k": 1}]})),
        None,
    );
    let got: Vec<(&str, &str)> = c
        .iter()
        .map(|c| (c.before.as_str(), c.after.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("Yes", "No"),
            ("a, b", "1, Yes"),
            ("[[\"x\"]]", "[{\"k\":1}]")
        ]
    );
}

// Closest test: `the_panel_names_who_which_item_when_to_the_second_and_from_where`, whose language is English; only a language written from
// right to left sets the time apart (issue #1938), and the tooltip text stays unmarked.
#[test]
fn in_arabic_the_when_line_of_the_panel_is_set_apart_and_the_tooltip_is_not() {
    let a = Entry {
        ip_address: None,
        user_agent: None,
        ..super::tests::sample_entry()
    };
    crate::i18n::set_language("ar");
    let tip = when_full(&a);
    let pairs = panel_pairs(&a, "Ana", None, "Articles", "7", tip.clone());
    crate::i18n::set_language("en");
    let when = &pairs[3].1;
    assert_eq!(*when, format!("\u{2068}{tip}\u{2069}"));
    assert!(!tip.contains('\u{2068}'), "{tip}");
}

// Closest test: `bookkeeping_fields_come_last_and_are_marked` (`details_tests.rs`), whose entry belongs to no file; the uploader is named by the
// people of the page, which `changes_with` does not have (issue #2026).
#[test]
fn the_entry_of_a_file_names_the_uploader_and_files_away_what_only_the_server_needs() {
    let people: Vec<headla_wire::users::User> = serde_json::from_value(json!([
        {"id": "41cf1b94-eb5e-4a3b-9c1d-000000000001", "email": "ana@example.com", "first_name": "Ana"}
    ]))
    .expect("people");
    let mut a = super::tests::sample_entry();
    a.collection = "files".into();
    a.after = fields(json!({
        "filename": "Holiday photo.png", "storage": "local", "checksum": "ab12cd34",
        "uploaded_by": "41cf1b94-eb5e-4a3b-9c1d-000000000001", "size": 132
    }));
    let mut all = changes_with(&a.before, &a.after, None, &|_, _| None);
    super::super::file_words::refine(&a, Some(&people), &mut all);
    let listed: Vec<(&str, bool)> = all.iter().map(|c| (c.field.as_str(), c.system)).collect();
    let says = |f: &str| all.iter().find(|c| c.field == f).map(|c| c.after.clone());
    assert_eq!(says("uploaded_by").as_deref(), Some("Ana"));
    // A new file has no uploader before: a dash, not a person that was deleted.
    let before = all
        .iter()
        .find(|c| c.field == "uploaded_by")
        .map(|c| c.before.as_str());
    assert_eq!(before, Some("—"));
    // The bookkeeping fields come last, so the file's own fields stay together under the title.
    assert_eq!(
        listed.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
        [false, false, false, true, true]
    );
    assert!(listed.contains(&("storage", true)) && listed.contains(&("checksum", true)));
    // The people could not be read: no raw id either.
    let mut unknown = changes_with(&a.before, &a.after, None, &|_, _| None);
    super::super::file_words::refine(&a, None, &mut unknown);
    assert_eq!(
        unknown
            .iter()
            .find(|c| c.field == "uploaded_by")
            .map(|c| c.after.as_str()),
        Some("Unknown person")
    );
    // An entry of another collection keeps its fields as they are.
    let mut other = changes_with(&a.before, &a.after, None, &|_, _| None);
    a.collection = "articles".into();
    super::super::file_words::refine(&a, Some(&people), &mut other);
    assert!(other.iter().all(|c| !c.system));
}
