//! The model import in the schema service (issue #459), over the fakes: only a caller who may make collections imports or
//! previews, the whole import is one plan recorded once, a preview writes nothing, a collection of another ID type is reported
//! and left, an export the project already holds changes nothing, and a wrong icon refuses everything.
//!
//! The closest tests are `a_relation_is_made_by_the_schema_editor_and_recorded` and
//! `only_someone_who_may_change_the_schema_makes_a_relation` in `relations_tests.rs`: they make one relation from a request, and an
//! import needs an export of its own as input, so these are new cases (that file is near its 300-line limit too).

use super::*;
use crate::testing::{actions, services};
use headla_core::FieldType;

fn coll(name: &str, id_type: &str) -> Collection {
    Collection {
        collection: name.into(),
        id_type: id_type.into(),
        fields: vec![
            Field::primary_key_for(id_type),
            Field::new("title", FieldType::String),
        ],
        ..Default::default()
    }
}

fn project() -> Snapshot {
    Snapshot {
        collections: vec![coll("notes", "uuid4")],
        ..Default::default()
    }
}

fn applied(f: &crate::testing::Fakes) -> Vec<Vec<String>> {
    f.schema
        .applied
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default()
}

#[tokio::test]
async fn an_import_is_one_plan_recorded_once_and_reports_what_it_leaves() {
    let (s, f) = services(project());
    let sys = Caller::system(None);
    let export = vec![coll("events", "uuid7"), coll("notes", "number")];
    let done = s
        .schema
        .import_model(&export, &sys)
        .await
        .expect("imported");
    assert_eq!(done.collections, vec!["events".to_string()]);
    assert_eq!(done.kept.len(), 1);
    assert_eq!(done.kept[0].collection, "notes");
    assert_eq!(actions(&f.log), vec!["create collections events"]);
    let plans = applied(&f);
    assert_eq!(plans.len(), 1, "one transaction");
    assert!(
        plans[0][0].contains("\"events\" ( \"id\" uuid PRIMARY KEY"),
        "{plans:?}"
    );
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(1));
}

#[tokio::test]
async fn an_export_the_project_holds_changes_nothing() {
    let (s, f) = services(project());
    let done = s
        .schema
        .import_model(&[coll("notes", "uuid4")], &Caller::system(None))
        .await
        .expect("nothing to do is no error");
    assert_eq!(done, Imported::default());
    assert!(applied(&f).is_empty() && actions(&f.log).is_empty());
    assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(0));
}

#[tokio::test]
async fn only_someone_who_may_make_collections_imports_or_previews() {
    let (s, f) = services(project());
    let export = vec![coll("events", "uuid7")];
    assert!(s
        .schema
        .import_model(&export, &Caller::anon())
        .await
        .is_err());
    assert!(s
        .schema
        .preview_import(&export, &Caller::anon())
        .await
        .is_err());
    assert!(applied(&f).is_empty() && actions(&f.log).is_empty());
}

#[tokio::test]
async fn a_preview_writes_nothing_and_a_wrong_part_refuses_everything() {
    let (s, f) = services(project());
    let sys = Caller::system(None);
    let ImportPreview { sql, changes, kept } = s
        .schema
        .preview_import(&[coll("events", "uuid7"), coll("notes", "number")], &sys)
        .await
        .expect("previewed");
    assert!(
        sql.iter().any(|q| q.contains("CREATE TABLE \"events\"")),
        "{sql:?}"
    );
    assert_eq!(kept.len(), 1);
    let names: Vec<(&str, bool)> = changes.iter().map(|c| (c.label.as_str(), c.made)).collect();
    assert_eq!(names, [("Events", true)], "the preview names what it makes");
    let mut odd = coll("pages", "number");
    odd.icon = "no such icon".into();
    let refused = s
        .schema
        .import_model(&[coll("events", "uuid7"), odd], &sys)
        .await;
    assert!(refused.is_err());
    let mut red = coll("pages", "number");
    red.color = "red".into();
    assert!(s.schema.preview_import(&[red], &sys).await.is_err());
    // The search language of an export is checked like one a request sends (merge gate of #293): only a plain name is taken.
    let mut odd_language = coll("pages", "number");
    odd_language.search_language = "english'); DROP TABLE notes; --".into();
    let refused = s.schema.preview_import(&[odd_language], &sys).await;
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| format!("{e:?}").contains("search_language")),
        "{refused:?}"
    );
    assert!(applied(&f).is_empty() && actions(&f.log).is_empty());
}

/// Every name and value of a collection of the export is checked as `POST /collections` and `PATCH /collections` check it.
/// The closest test is `a_preview_writes_nothing_and_a_wrong_part_refuses_everything` above; these cases would take it past the
/// 50-line limit, so they have a test of their own.
#[tokio::test]
async fn every_name_and_value_of_a_collection_is_checked() {
    let (s, f) = services(project());
    let sys = Caller::system(None);
    let wrong: [fn(&mut Collection); 10] = [
        |c| c.label = Some("x".repeat(101)),
        |c| c.label = Some("Line\nbreak".into()),
        |c| c.group = Some("g".repeat(61)),
        |c| c.sort = 10_001,
        |c| c.singular = Some("s".repeat(41)),
        |c| c.plural = Some("Tab\there".into()),
        |c| c.title_field = Some("missing".into()),
        // The form layout of a field (issue #284): a long or control-character heading, and a fold with no heading.
        |c| c.fields[1].section = Some("h".repeat(200)),
        |c| c.fields[1].section = Some("Bad\u{7}heading".into()),
        |c| c.fields[1].collapsible = true,
    ];
    for (i, spoil) in wrong.iter().enumerate() {
        let mut c = coll("pages", "number");
        spoil(&mut c);
        let refused = s.schema.preview_import(&[c.clone()], &sys).await;
        assert!(refused.is_err(), "case {i} is accepted: {c:?}");
    }
    let mut fine = coll("pages", "number");
    fine.title_field = Some("title".into());
    fine.label = Some("  Pages ".into());
    fine.fields[1].section = Some("  Details ".into());
    fine.fields[1].collapsible = true;
    assert!(s.schema.preview_import(&[fine], &sys).await.is_ok());
    assert!(applied(&f).is_empty() && actions(&f.log).is_empty());
    // An empty icon is the default icon, and a blank title field is none.
    let mut blank = coll("pages", "number");
    blank.title_field = Some("  ".into());
    let checked = checked_options(&blank).expect("checked");
    assert_eq!(
        (checked.icon.as_str(), checked.title_field),
        ("folder", None)
    );
    // A heading is stored trimmed, and one of only spaces is none, which a fold cannot stand on.
    let mut spaced = coll("pages", "number");
    spaced.fields[1].section = Some("  Details ".into());
    let checked = checked_options(&spaced).expect("checked");
    assert_eq!(checked.fields[1].section.as_deref(), Some("Details"));
    spaced.fields[1].section = Some("   ".into());
    assert_eq!(
        checked_options(&spaced).expect("checked").fields[1].section,
        None
    );
    spaced.fields[1].collapsible = true;
    assert!(checked_options(&spaced).is_err());
}

/// Help Headla wrote that comes translated in an import is saved in English, and a person's own as it came (issue #1313). A new test:
/// `every_name_and_value_of_a_collection_is_checked` above is at the 50-line limit.
#[test]
fn translated_help_of_a_made_field_is_imported_in_english() {
    let mut c = coll("pages", "number");
    let english = c.fields[0].help_text.clone();
    let key = Some("field-help-primary-key");
    let arabic = i18n::builtin::field_help("ar", key, &english);
    assert_ne!(arabic, english);
    c.fields
        .iter_mut()
        .for_each(|f| f.help_text = arabic.clone());
    let checked = checked_options(&c).expect("checked");
    let help: Vec<_> = checked.fields.iter().map(|f| &f.help_text).collect();
    assert_eq!(help, [&english, &arabic]);
}
