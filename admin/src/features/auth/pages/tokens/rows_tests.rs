//! Tests of the tokens table: its rows, its columns and their widths, sorting, and which tokens can be revoked.

use super::*;
use crate::components::data_table::narrowest;

fn token(id: &str, status: &str) -> ApiToken {
    ApiToken {
        id: id.into(),
        name: "CI".into(),
        role: "r1".into(),
        prefix: "hla_ab12".into(),
        status: status.into(),
        created: "2026-11-25T10:00:00Z".into(),
        ..ApiToken::default()
    }
}

#[test]
fn a_token_row_shows_the_role_name_and_never_for_missing_dates() {
    let roles = vec![Role {
        id: "r1".into(),
        key: None,
        name: "Reader".into(),
        ..Role::default()
    }];
    let r = &rows(&[token("t1", "active")], &roles)[0];
    // The secret is shown once, at its making; the list shows it masked with its short ending, never the raw key.
    assert_eq!(
        r.text[0..3],
        ["CI", "Reader", "\u{2022}\u{2022}\u{2022}\u{2022} ab12"]
    );
    assert_eq!(
        (r.text[3].as_str(), r.text[4].as_str()),
        ("Active", "Never")
    );
    assert_eq!(r.text[5], "Never", "not used yet");
    assert_eq!(
        r.details.last().map(|d| d.1.as_str()),
        Some("25 Nov 2026 at 10:00 UTC"),
        "the moment it was made, with its time"
    );
    assert!(r.open.is_none(), "a token has no page of its own");
    // A moment is one line, as every list writes it (review 2 of issue #109): its column is as wide as the widest moment. The
    // table fits its card beside the settings menu with Last used and Created in the Columns menu and in the details, not shown at first (issue #1519).
    let cols = columns(false, &[], &[]);
    let col = |key: &str| {
        cols.iter()
            .find(|c| c.key == key)
            .cloned()
            .unwrap_or_else(|| Column::new("", ""))
    };
    assert_eq!(col("last_used").min, date_width(Style::DateTime));
    assert!(columns(true, &[], &[]).iter().all(|c| c.visible));
    assert_eq!(col("created").min, date_width(Style::DateTime));
    assert!(!col("created").visible && !col("last_used").visible);
    assert!(col("expires").visible && col("prefix").visible);
    assert!(
        columns(true, &[], &[]).iter().all(|c| c.visible),
        "a phone's card names every column"
    );
}

// The closest test is the one above; it cannot take these lines, because it is at the limit of 50 lines for a function.
#[test]
fn the_end_of_a_token_is_written_as_a_moment_in_a_column_of_its_width() {
    // Issues #982 and #1519: the end is written as every moment is (not as the raw "2090-12-28"), with time and zone, so its column's width is the width of what it shows.
    let day = ApiToken {
        expires: Some("2090-12-28T17:29:59Z".into()),
        ..token("t2", "active")
    };
    let r = &rows(&[day], &[])[0];
    // The tooltip says the exact moment (issue #1384); the zones of a reader are read in the browser (the step `tokens-expiry`).
    assert_eq!(r.text[4], "2090-12-28T17:29:59Z UTC");
    assert_eq!(
        r.details[3].1, "28 Dec 2090 at 17:29:59 UTC",
        "a touch screen has no tooltip (issue #1519): the details have the seconds"
    );
    let cols = columns(false, &[], &[]);
    let least = cols.iter().find(|c| c.key == "expires").map(|c| c.min);
    assert_eq!(
        least,
        Some(date_width(Style::DateTime) + EXACT_PX),
        "room for the seconds"
    );
}

// The closest test is `a_token_row_shows_the_role_name_and_never_for_missing_dates`; it reads cells, not the order of the rows.
#[test]
fn every_column_of_the_table_sorts() {
    let roles = vec![Role {
        id: "r1".into(),
        name: "Reader".into(),
        ..Role::default()
    }];
    let (old, new) = (
        token("a", "active"),
        ApiToken {
            created: "2026-12-17T10:00:00Z".into(),
            ..token("b", "active")
        },
    );
    assert!(
        columns(false, &[], &[]).iter().all(|c| c.sortable),
        "every header has its arrows, as Roles and Users do"
    );
    assert!(SORTABLE
        .iter()
        .all(|c| columns(false, &[], &[]).iter().any(|k| k.key == *c)));
    assert!(sort_key(&old, &roles, "created") < sort_key(&new, &roles, "created"));
    assert_eq!(sort_key(&old, &roles, "role"), SortKey::text("Reader"));
    assert_eq!(
        sort_key(&old, &roles, "last_used"),
        SortKey::Null,
        "never used"
    );
}

// The closest test is `every_column_of_the_table_sorts`; it has two moments a day apart, this one is the order of moments that differ by a fraction (issue #1519).
#[test]
fn a_moment_with_a_fraction_sorts_by_its_time_not_by_its_text() {
    let ends = |at: &str| ApiToken {
        expires: Some(at.into()),
        ..token("t", "active")
    };
    // As text "…59.5Z" is before "…59Z" (a point is less than a Z), as time it is after.
    let (whole, half) = (ends("2026-12-01T10:00:59Z"), ends("2026-12-01T10:00:59.5Z"));
    assert!(sort_key(&whole, &[], "expires") < sort_key(&half, &[], "expires"));
    let later = ends("2026-12-01T10:01:00Z");
    assert!(sort_key(&half, &[], "expires") < sort_key(&later, &[], "expires"));
    // An offset is the same moment: 11:00 at +01:00 is 10:00 UTC.
    let east = ends("2026-12-01T11:00:59+01:00");
    assert_eq!(
        sort_key(&east, &[], "expires"),
        sort_key(&whole, &[], "expires")
    );
    // The tooltip and the details have the exact end.
    let r = &rows(&[ends("2026-12-01T10:00:59.25Z")], &[])[0];
    assert_eq!(r.text[4], "2026-12-01T10:00:59.25Z UTC");
    assert_eq!(r.details[3].1, "1 Dec 2026 at 10:00:59.25 UTC");
    // A token that ends on the minute reads as every other moment, with no seconds.
    let r = &rows(&[ends("2026-12-01T10:00:00Z")], &[])[0];
    assert_eq!(r.details[3].1, "1 Dec 2026 at 10:00 UTC");
    // Seconds without a fraction show the seconds.
    let r = &rows(&[ends("2026-12-30T23:59:59Z")], &[])[0];
    assert_eq!(r.details[3].1, "30 Dec 2026 at 23:59:59 UTC");
}

fn named(name: &str) -> ApiToken {
    ApiToken {
        name: name.into(),
        ..token("t", "active")
    }
}

fn min_of(cols: &[Column], key: &str) -> u32 {
    cols.iter().find(|c| c.key == key).map_or(0, |c| c.min)
}

// The closest test is `every_column_of_the_table_sorts`; it reads sorting, not widths, so the width rule has its own case.
#[test]
fn the_name_column_follows_the_names_and_leaves_the_other_columns_their_room() {
    let name = |names: &[&str]| {
        let tokens: Vec<ApiToken> = names.iter().map(|n| named(n)).collect();
        min_of(&columns(false, &tokens, &[]), "name")
    };
    // A heading "Name" of 13 px bold with its arrows and its menu button took 100 px in the browser: the least the column gets.
    assert!((88..=100).contains(&name(&["CI"])), "{}", name(&["CI"]));
    // The browser drew the Arabic name in 67 px (the step `tokens-names`); a cell has 24 px of padding.
    assert!(name(&["CI", "خادم الموقع"]) > name(&["CI"]));
    assert!(name(&["خادم الموقع", "CI"]) >= 67 + 24);
    // A name of two words is on one line whatever the others need: the browser drew "Website build" in 91 px and "Reader check" in 92 px.
    assert!(name(&["Website build"]) >= 92 + 24);
    // The longest name there may be asks for no more than that; the rest of it goes on on the next line.
    assert_eq!(name(&[&"W".repeat(80)]), 124);
    // Short names leave the room to spare to the end of the row: the column does not grow past what its names need.
    assert!(!columns(false, &[], &[]).iter().any(|c| c.grow));
}

/// The pixels, at the default text size, of the token `name` of the stylesheet (`--navbar-w: 16.5rem;`).
fn css_px(name: &str) -> u32 {
    let css = include_str!("../../../../../styles/tokens/light.css");
    let value = css.split(&format!("  --{name}: ")).nth(1);
    let rem = value.and_then(|v| v.split("rem;").next());
    let rem: Option<f64> = rem.and_then(|v| v.parse().ok());
    (rem.unwrap_or_else(|| panic!("no --{name} in rem")) * 16.0).round() as u32
}

/// The width of the card beside the sidebar and the settings menu, from the tokens the layout reads (`shell.css`): the page has `--space-xl`
/// at each side and between the menu and the card, and the card has a frame of 1 px.
fn card_at(window: u32) -> u32 {
    window - css_px("navbar-w") - css_px("hub-w") - 3 * css_px("space-xl") - 2
}

// The closest test is `the_name_column_follows_the_names_and_leaves_the_other_columns_their_room`; it reads one column, this one the sum against the card.
#[test]
fn the_columns_fit_the_card_at_1440_px_with_every_heading_whole() {
    // Only the drawn columns take room: on a wide window Last used and Created wait in the Columns menu (review 2 of issue #109, issue #1519).
    let role = |name: &str| Role {
        id: "r1".into(),
        name: name.into(),
        ..Role::default()
    };
    let tokens = [named(&"W".repeat(80))];
    let cols = columns(false, &tokens, &[role(&"W".repeat(80))]);
    let (sum, card) = (narrowest(&cols), card_at(1440));
    assert!(sum <= card, "{sum} px of columns in a {card} px card");
    // Measured in the browser: the heading "Role" with its arrows and its menu button takes 92 px.
    assert!(min_of(&cols, "role") >= 92);
    // The words of a role hold their room too, up to 124 px.
    assert_eq!(min_of(&cols, "role"), 124);
    let short = columns(false, &tokens, &[role("CI")]);
    assert_eq!(min_of(&short, "role"), heading_width("Role"));
    // A masked token ("•••• ab12", nine signs) is whole beside its heading.
    assert_eq!(
        min_of(&cols, "prefix"),
        heading_width("Token").max(9 * 9 + 24)
    );
    // "Status" is wider than "Active" but no wider than the badge of "Revoked".
    assert_eq!(
        min_of(&cols, "status"),
        badge_width(&["revoked"]).max(heading_width("Status"))
    );
}

#[test]
fn a_role_that_may_not_be_read_is_never_shown_by_its_id() {
    // Issue #1574: a person may read the tokens and not the roles.
    let r = &rows(&[token("t1", "active")], &[])[0];
    assert_eq!(r.text[1], "Not shown");
    assert_eq!(r.details[0].1, "Not shown");
}

#[test]
fn only_tokens_that_are_not_revoked_are_offered_for_revoking() {
    let list = vec![
        token("a", "active"),
        token("b", "revoked"),
        token("c", "expired"),
    ];
    let picked: Vec<String> = ["a", "b", "x"].iter().map(|s| s.to_string()).collect();
    assert_eq!(revocable(&list, &picked), vec!["a".to_string()]);
}

// The closest test is `a_token_row_shows_the_role_name_and_never_for_missing_dates`; it cannot be extended because it is one long test of
// the plain case, and this is the built-in role whose own name ("Signed in") reads like a state in a column of roles (issue #1169).
#[test]
fn the_role_of_every_signed_in_person_says_who_has_it() {
    let roles = vec![Role {
        id: AUTHENTICATED_ROLE.into(),
        name: "Signed in".into(),
        ..Role::default()
    }];
    let every = ApiToken {
        role: AUTHENTICATED_ROLE.into(),
        ..token("t2", "active")
    };
    assert_eq!(rows(&[every], &roles)[0].text[1], "Everyone signed in");
}

// The closest test is `the_end_of_a_token_is_written_as_a_moment_in_a_column_of_its_width`, which reads the details in English; only a language
// written from right to left sets the three dates of the panel apart (issue #1938), and "Never" stays plain.
#[test]
fn in_arabic_the_dates_of_the_panel_are_set_apart_and_never_is_plain() {
    let used = ApiToken {
        expires: Some("2090-12-28T17:29:59Z".into()),
        last_used: Some("2026-11-26T08:00:00Z".into()),
        ..token("t3", "active")
    };
    crate::i18n::set_language("ar");
    let (with, without) = (
        &rows(&[used], &[])[0],
        &rows(&[token("t4", "active")], &[])[0],
    );
    let (with, without) = (with.details.clone(), without.details.clone());
    crate::i18n::set_language("en");
    for line in [3, 4, 5] {
        let text = &with[line].1;
        assert!(
            text.starts_with('\u{2068}') && text.ends_with('\u{2069}'),
            "{text}"
        );
    }
    assert!(without[3..5].iter().all(|(_, v)| !v.contains('\u{2068}')));
}
