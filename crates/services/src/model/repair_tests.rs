//! Which stored search switches a start repairs, and that it says so in the log (issues #1008 and #1116).

use super::*;
use crate::testing::{logs, services};

fn long_text(name: &str, searchable: bool, hidden: bool) -> Field {
    Field {
        searchable,
        hidden,
        full_text: true,
        ..Field::new(name, FieldType::Text)
    }
}

// Closest test: `a_start_repairs_the_search_switches_of_an_existing_project` in `crates/services/tests/search.rs`, which runs the repair on
// PostgreSQL; the log lines can only be read with the capture of this crate, and that test is at the 50-line limit.
#[tokio::test]
async fn every_repaired_field_is_named_in_the_log_with_what_it_lost() {
    let mut stamp = Field::new("made", FieldType::DateTime);
    stamp.kind = Some("date-created".into());
    stamp.hidden = true;
    stamp.searchable = true;
    let posts = Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            long_text("body", true, false),
            long_text("draft", false, false),
            long_text("notes", true, true),
            stamp,
        ],
        ..Default::default()
    };
    let (s, _) = services(Snapshot {
        collections: vec![posts],
        ..Default::default()
    });
    let (logged, _capture) = logs::capture_lines();
    let repaired = s.schema.repair_search().await.unwrap();
    assert_eq!(repaired, ["posts.draft", "posts.notes", "posts.made"]);
    let lines: Vec<String> = logs::names(&logged)
        .into_iter()
        .filter(|l| l.contains("search switches"))
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    for (line, (field, search_off, words_off)) in lines.iter().zip([
        ("posts.draft", false, true),
        // Hidden with its search on: search does look in it, so losing the search by words is a change a person may notice.
        ("posts.notes", false, true),
        ("posts.made", true, false),
    ]) {
        for part in [
            format!("field={field} "),
            format!("search_off={search_off} "),
            format!("words_off={words_off} "),
        ] {
            assert!(line.contains(&part), "{part:?} is not in {line:?}");
        }
    }
}

// Closest test: the one above, whose fake database does not keep the stored field; this one looks at the field itself.
#[test]
fn a_repair_changes_only_the_switches_that_break_a_rule() {
    let mut c = Collection::default();
    let switches = |c: &Collection, f: &Field| repaired(c, f).map(|f| (f.searchable, f.full_text));
    assert_eq!(switches(&c, &long_text("body", true, false)), None);
    assert_eq!(
        switches(&c, &long_text("draft", false, false)),
        Some((false, false))
    );
    assert_eq!(
        switches(&c, &long_text("notes", true, true)),
        Some((true, false)),
        "a hidden field a person has searched stays searched, by its letters"
    );
    let mut hidden = Field::new("token", FieldType::String);
    hidden.hidden = true;
    assert_eq!(switches(&c, &hidden), None, "a person's own hidden field");
    // The order of the links is Headla's in a junction only (issue #1840).
    let mut order = Field::new("link_order", FieldType::Uuid);
    (order.hidden, order.searchable) = (true, true);
    assert_eq!(switches(&c, &order), None, "a person's own field");
    c.fields = vec![
        Field::new("a", FieldType::M2o),
        Field::new("b", FieldType::M2o),
    ];
    c.indexes = vec![Index {
        name: "pair".into(),
        fields: vec!["a".into(), "b".into()],
        unique: true,
    }];
    assert_eq!(switches(&c, &order), Some((false, false)));
}
