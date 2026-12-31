//! Tests of the columns and rows of the items table.

use super::*;
use crate::components::date_width;
use crate::i18n::dates::Style;

fn field(name: &str, kind: &str) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: kind.into(),
        ..Default::default()
    }
}

/// The keys of the columns a phone shows.
fn visible(cols: &[Column]) -> Vec<&str> {
    cols.iter()
        .filter(|c| c.visible)
        .map(|c| c.key.as_str())
        .collect()
}

/// The table `articles`: its key, a status with choices and the title first, then `more` (name, kind).
fn articles(more: &[(&str, &str)]) -> CollectionInfo {
    let id = FieldInfo {
        primary: true,
        ..field("id", "integer")
    };
    let status = FieldInfo {
        choices: vec!["draft".into()],
        ..field("status", "string")
    };
    let mut fields = vec![id, status, field("title", "string")];
    fields.extend(more.iter().map(|(name, kind)| field(name, kind)));
    CollectionInfo {
        name: "articles".into(),
        title_field: Some("title".into()),
        fields,
        ..Default::default()
    }
}

#[test]
fn narrow_kinds_are_fixed_and_text_shares_the_space() {
    let id = FieldInfo {
        primary: true,
        ..field("id", "integer")
    };
    assert_eq!(
        sizing(&id),
        (92, false),
        "the key is a short column of its own: \"ID\", its arrow and its menu button, and a three-digit ID"
    );
    assert_eq!(sizing(&field("views", "integer")), (84, false));
    assert_eq!(sizing(&field("featured", "boolean")), (104, false));
    assert_eq!(
        sizing(&field("published_on", "dateTime")),
        (date_width(Style::DateTime), false),
        "a date column is as wide as the language's widest date and time (issue #981)"
    );
    assert_eq!(sizing(&field("author", "m2o")), (130, false));
    let status = FieldInfo {
        choices: vec!["draft".into()],
        ..field("status", "string")
    };
    assert_eq!(sizing(&status), (120, false));
    assert_eq!(sizing(&field("title", "string")), (200, true));
    assert_eq!(sizing(&field("slug", "string")), (120, true));
    assert_eq!(sizing(&field("body", "text")), (260, true));
}

#[test]
fn on_a_phone_the_title_and_the_status_come_first_and_the_rest_starts_hidden() {
    let info = articles(&[("views", "integer")]);
    let cols = for_phone(&info, columns(&info), 0);
    assert_eq!(visible(&cols), ["title", "status"]);
    assert_eq!(cols[0].key, "title");
    assert_eq!(cols[1].key, "status");
    assert_eq!(cols.len(), 4, "no column is lost, they are only hidden");
    assert!(cols[2..].iter().all(|c| !c.visible));
    assert!(cols[0].min <= 170, "the title is narrow enough for a phone");
}

// The closest test is the one above (a phone); it cannot be extended because this is a tablet, which keeps two more narrow columns (issue #339).
#[test]
fn a_tablet_keeps_two_more_narrow_columns_after_the_title_and_the_status() {
    let info = articles(&[
        ("slug", "string"),
        ("views", "integer"),
        ("featured", "boolean"),
    ]);
    let shown = |extra: usize| -> Vec<String> {
        for_phone(&info, columns(&info), extra)
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.key.clone())
            .collect()
    };
    assert_eq!(shown(0), ["title", "status"]);
    let tablet = shown(2);
    assert_eq!(&tablet[..2], ["title", "status"]);
    assert_eq!(tablet.len(), 4);
    assert!(
        !tablet.iter().any(|k| k == "id"),
        "the key is not one of them"
    );
    a_phone_without_a_status_keeps_a_narrow_column(&info);
}

/// Part of the tablet test above: with no status, a phone keeps one narrow column in its place, a colour first (issue #249).
fn a_phone_without_a_status_keeps_a_narrow_column(info: &CollectionInfo) {
    // With no status, a phone keeps the first narrow column in its place, so the room beside the name is used (issue #249).
    let plain = CollectionInfo {
        fields: info
            .fields
            .iter()
            .filter(|f| f.field != "status")
            .cloned()
            .collect(),
        ..info.clone()
    };
    let phone: Vec<String> = for_phone(&plain, columns(&plain), 0)
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.key.clone())
        .collect();
    assert_eq!(phone.len(), 2, "{phone:?}");
    assert_eq!(phone[0], "title");
    assert_ne!(phone[1], "id");
    // A colour is narrow: its swatch is the column a phone keeps beside the name.
    let tint = FieldInfo {
        control: "color".into(),
        ..field("tint", "string")
    };
    let painted = CollectionInfo {
        fields: [vec![tint], plain.fields.clone()].concat(),
        ..plain.clone()
    };
    let kept: Vec<String> = for_phone(&painted, columns(&painted), 0)
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.key.clone())
        .collect();
    assert_eq!(kept, ["title", "tint"]);
    // With no narrow column at all (the authors: an ID, a name and an email), the next text column takes the place, so a phone row shows
    // what a wide window shows besides the ID, not the name alone (issue #545 review).
    let authors = CollectionInfo {
        name: "authors".into(),
        title_field: Some("name".into()),
        fields: vec![
            info.fields[0].clone(),
            field("name", "string"),
            field("email", "string"),
        ],
        ..Default::default()
    };
    let shown: Vec<String> = for_phone(&authors, columns(&authors), 0)
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.key.clone())
        .collect();
    assert_eq!(shown, ["name", "email"]);
}

#[test]
fn row_ids_open_the_item_page() {
    assert_eq!(
        route_of("articles", "7"),
        Some(Route::Items(items::Route::Edit(
            "articles".into(),
            7.into()
        )))
    );
    // "x" is a text key since issue #509; text with a space is no key of any kind.
    assert_eq!(route_of("articles", "x y"), None);
    let about = headla_core::Key::read("about-us");
    assert!(about.is_some());
    assert_eq!(
        route_of("pages", "about-us"),
        about.map(|k| Route::Items(items::Route::Edit("pages".into(), k)))
    );
}

// The closest test is the phone one above; it cannot be extended because it counts its four columns, and this one needs a slug (issue #341).
#[test]
fn short_texts_share_the_free_room_and_numbers_and_ids_line_up_on_the_right() {
    let id = FieldInfo {
        primary: true,
        ..field("id", "integer")
    };
    let info = CollectionInfo {
        name: "articles".into(),
        title_field: Some("title".into()),
        fields: vec![
            id,
            field("title", "string"),
            field("slug", "string"),
            field("views", "integer"),
        ],
        ..Default::default()
    };
    let cols = columns(&info);
    let by = |k: &str| {
        cols.iter()
            .find(|c| c.key == k)
            .cloned()
            .unwrap_or_else(|| Column::new(k, k))
    };
    assert!(by("title").grow, "the title takes the free room");
    assert!(
        by("slug").grow,
        "a slug shares it, so it is not cut (issue #341)"
    );
    assert!(by("title").min > by("slug").min, "the title starts widest");
    assert!(by("views").numeric, "numbers are right-aligned");
    assert!(by("id").numeric, "an ID too: one style for every ID column");
    assert_eq!(
        by("id").min,
        96,
        "room for ID, its arrow and its menu button"
    );
}

// The closest test is `narrow_kinds_are_fixed_and_text_shares_the_space`; it cannot be extended, because it checks widths, and this
// checks which fields are columns at all (issue #586) and which fields the table asks for (issue #730).
#[test]
fn a_field_the_person_may_not_read_is_not_a_column() {
    let write_only = |f: FieldInfo| FieldInfo {
        rights: crate::app::state::FieldRights {
            read: false,
            create: true,
            update: true,
        },
        ..f
    };
    let info = CollectionInfo {
        name: "articles".into(),
        fields: vec![
            field("title", "string"),
            write_only(field("secret_note", "string")),
            write_only(field("owner", "m2o")),
            field("author", "m2o"),
        ],
        ..Default::default()
    };
    let keys: Vec<String> = columns(&info).into_iter().map(|c| c.key).collect();
    assert_eq!(
        keys,
        ["title", "author"],
        "no empty column for a field the person may not read"
    );
    // A write-only relation (`/fields`: `can_read` false, `can_create` and `can_update` true) is not asked for: its read is refused (#730).
    assert_eq!(fields(&info), ["*", "author.*"]);
}

// The closest test is `on_a_phone_the_title_and_the_status_come_first_and_the_rest_starts_hidden`; it cannot be extended because its collection
// has every right, and this one has first choice field and title the person may not read (issue #586).
#[test]
fn a_phone_picks_the_title_and_the_status_only_from_fields_the_person_may_read() {
    let blocked = |f: FieldInfo| FieldInfo {
        rights: crate::app::state::FieldRights {
            read: false,
            ..Default::default()
        },
        ..f
    };
    let choice = |name: &str| FieldInfo {
        choices: vec!["a".into()],
        ..field(name, "string")
    };
    let info = CollectionInfo {
        name: "articles".into(),
        title_field: Some("title".into()),
        fields: vec![
            blocked(choice("secret_status")),
            blocked(field("title", "string")),
            field("name", "string"),
            choice("status"),
            field("views", "integer"),
        ],
        ..Default::default()
    };
    let cols = for_phone(&info, columns(&info), 0);
    assert_eq!(
        visible(&cols),
        ["name", "status"],
        "the next readable fields take the places"
    );
    assert!(cols
        .iter()
        .all(|c| c.key != "secret_status" && c.key != "title"));
    // The same rule everywhere: the helper lists the readable fields, the label field skips an unreadable title.
    assert_eq!(info.label_field().as_deref(), Some("name"));
    let names: Vec<&str> = info.readable_fields().map(|f| f.field.as_str()).collect();
    assert_eq!(names, ["name", "status", "views"]);
}
