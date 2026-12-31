//! Tests of `model_view` (issue #577). The closest test is `columns::tests::column_lists_hide_and_refuse_columns`, which hides a
//! column on read; it cannot be extended: it checks the read grants of one collection only, and `columns.rs` would pass 300 lines.

use super::*;
use crate::decide::tests::grant;
use headla_core::items::rules::Rule;

/// A collection named `name` with these text columns.
fn table(name: &str, columns: &[&str]) -> Collection {
    Collection {
        collection: name.into(),
        fields: columns
            .iter()
            .map(|n| Field::new(n, FieldType::String))
            .collect(),
        ..Default::default()
    }
}

/// A grant of the role `writer` with a column list.
fn columns(coll: &str, privilege: &str, cols: &[&str]) -> Grant {
    let mut g = grant("writer", coll, privilege, "allow");
    g.columns = Some(cols.iter().map(|c| c.to_string()).collect());
    g
}

/// A rule that always holds.
fn rule(action: &str, value: Option<&str>) -> Rule {
    Rule {
        action: action.into(),
        when: "true".into(),
        value: value.map(String::from),
        message: None,
    }
}

/// The formula of the field and the actions of its rules.
fn worked_out(f: &Field) -> (Option<&str>, Vec<&str>) {
    let actions = f.rules.iter().map(|r| r.action.as_str()).collect();
    (f.formula.as_deref(), actions)
}

/// `articles.notes` lists the notes whose `article` holds the article; `articles.tags` the tags linked through `articles_tags`
/// (`articles_id` holds the article, `tags_id` the tag); `articles.editor` points at a user of `staff`; `articles.owner` points at
/// the people who sign in (`users`), whose grants are on `headla:users`, and still holds a formula and a `set` rule from before these
/// were refused on a link (issue #1438), beside a rule that gives no value.
fn links() -> Vec<Field> {
    let mut notes = Field::new("notes", FieldType::O2m);
    notes.related_collection = Some("notes".into());
    notes.related_field = Some("article".into());
    let mut tags = Field::new("tags", FieldType::M2m);
    tags.related_collection = Some("tags".into());
    tags.junction_collection = Some("articles_tags".into());
    tags.junction_field = Some("articles_id".into());
    tags.related_field = Some("tags_id".into());
    let mut editor = Field::new("editor", FieldType::M2o);
    editor.related_collection = Some("staff".into());
    let mut owner = Field::new("owner", FieldType::Uuid);
    owner.related_collection = Some("users".into());
    owner.formula = Some("title".into());
    owner.rules = vec![rule("set", Some("title")), rule("required", None)];
    vec![notes, tags, editor, owner]
}

fn articles() -> Collection {
    let mut c = table("articles", &["id", "title", "secret_note", "body"]);
    c.fields.extend(links());
    c.title_field = Some("body".into());
    let index = |name: &str, fields: &[&str]| Index {
        name: name.into(),
        fields: fields.iter().map(|f| f.to_string()).collect(),
        unique: false,
    };
    c.indexes = vec![
        index("by_body", &["title", "body"]),
        index("by_title", &["title"]),
    ];
    c
}

/// The writer reads the titles and links of the articles, creates title and secret note, updates the secret note only; reads the
/// text of the notes (not the article they belong to), the tag end of the junction (not the article end), and nothing of `staff`.
/// The writer may read the users; the reader reads every column of the articles and may not read the users.
/// The builder may read the whole model and no item. The maker may add to the model and not read it; the writer is a maker too, and
/// may also change the model.
/// "w" is a writer, "r" a reader, "b" a builder, "m" a maker.
pub(super) async fn world() -> Option<Access> {
    let snap = Snapshot {
        collections: vec![
            articles(),
            table("notes", &["id", "text", "article"]),
            table("articles_tags", &["id", "articles_id", "tags_id"]),
            table("tags", &["id", "name"]),
            table("staff", &["id", "email"]),
        ],
        grants: vec![
            columns(
                "articles",
                "select",
                &["title", "notes", "tags", "editor", "owner"],
            ),
            columns("articles", "insert", &["title", "secret_note"]),
            columns("articles", "update", &["secret_note"]),
            columns("notes", "select", &["text"]),
            columns("articles_tags", "select", &["tags_id"]),
            columns("tags", "select", &["name"]),
            grant("writer", "headla:users", "select", "allow"),
            grant("reader", "articles", "select", "allow"),
            grant("builder", "headla:schema", "select", "allow"),
            grant("maker", "headla:schema", "insert", "allow"),
            grant("writer", "headla:schema", "update", "allow"),
        ],
        user_roles: vec![
            UserRole {
                user_id: "w".into(),
                role_id: "writer".into(),
            },
            UserRole {
                user_id: "r".into(),
                role_id: "reader".into(),
            },
            UserRole {
                user_id: "b".into(),
                role_id: "builder".into(),
            },
            UserRole {
                user_id: "m".into(),
                role_id: "maker".into(),
            },
            UserRole {
                user_id: "w".into(),
                role_id: "maker".into(),
            },
        ],
        ..Default::default()
    };
    Access::build(snap).await.ok()
}

fn seen<'a>(model: &'a [SeenCollection], name: &str) -> Option<&'a SeenCollection> {
    model.iter().find(|c| c.collection == name)
}

/// (field, read, create, update) of each field the caller sees.
pub(super) fn rights(c: Option<&SeenCollection>) -> Vec<(String, bool, bool, bool)> {
    c.into_iter()
        .flat_map(|c| c.fields())
        .map(|f| {
            let r = f.rights();
            (f.field().field.clone(), r.read, r.create, r.update)
        })
        .collect()
}

pub(super) fn row(
    name: &str,
    read: bool,
    create: bool,
    update: bool,
) -> (String, bool, bool, bool) {
    (name.into(), read, create, update)
}

#[tokio::test]
async fn a_field_is_shown_when_any_grant_covers_its_column_with_what_it_may_do() {
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    let model = model_view(&access, &access.caller_for("w"));
    // `body` is covered by no grant: left out. `secret_note` may be created and updated, never read: shown, flagged.
    assert_eq!(
        rights(seen(&model, "articles")),
        [
            row("id", true, true, true),
            row("title", true, true, false),
            row("secret_note", false, true, true),
            row("notes", true, false, false),
            row("tags", true, false, false),
            row("editor", true, false, false),
            row("owner", true, false, false),
        ]
    );
    // A collection with no grant at all is left out, as are the columns it may not use of the others.
    let names: Vec<&str> = model.iter().map(|c| c.collection.as_str()).collect();
    assert_eq!(names, ["articles", "notes", "articles_tags", "tags"]);
    assert_eq!(
        rights(seen(&model, "notes")),
        [
            row("id", true, false, false),
            row("text", true, false, false)
        ]
    );
}

#[tokio::test]
async fn a_shown_field_names_no_hidden_column_or_collection() {
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    let model = model_view(&access, &access.caller_for("w"));
    let Some(a) = seen(&model, "articles") else {
        panic!("articles are seen");
    };
    let names = |f: &str| {
        let f = a.field(f).cloned().unwrap_or_else(|| panic!("{f} is seen"));
        (
            f.related_collection,
            f.related_field,
            f.junction_collection,
            f.junction_field,
        )
    };
    let some = |s: &str| Some(s.to_string());
    // `notes.article` is hidden: the one-to-many keeps its collection and loses the back-pointing column.
    assert_eq!(names("notes"), (some("notes"), None, None, None));
    // The tag end of the junction is seen, the article end is not.
    assert_eq!(
        names("tags"),
        (some("tags"), some("tags_id"), some("articles_tags"), None)
    );
    // `staff` is not seen at all: the link names no collection.
    assert_eq!(names("editor"), (None, None, None, None));
    // The users are seen through the grant on `headla:users`: the link to them keeps its collection (review of #577).
    assert_eq!(names("owner"), (some("users"), None, None, None));
    // Whoever sees that it is a link sees what is stored on it, so it can be taken away.
    let owner = a.field("owner").map(worked_out);
    assert_eq!(owner, Some((Some("title"), vec!["set", "required"])));
    // The title field and the index that use the hidden `body` go; the index of seen columns stays.
    assert_eq!(a.title_field, None);
    let indexes: Vec<&str> = a.indexes.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(indexes, ["by_title"]);
    // The reader may not read the users: the same link names no collection.
    let model = model_view(&access, &access.caller_for("r"));
    let owner = seen(&model, "articles").and_then(|a| a.field("owner"));
    assert_eq!(owner.map(|f| f.related_collection.clone()), Some(None));
    // It still reads as a person, never as a raw id (issue #586).
    let shown = owner.map(|f| (f.effective_control().id(), f.effective_format().id()));
    assert_eq!(shown, Some(("user", "user-name")));
    // Without the name it reads as a plain uuid, so the formula and the rule that do nothing on a link are left out (issue #1438).
    assert_eq!(owner.map(worked_out), Some((None, vec!["required"])));
}

#[tokio::test]
async fn whoever_may_read_the_model_sees_all_of_it_with_their_own_rights() {
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    // Positive control: the same answer for a builder has every column and every name of the links.
    let model = model_view(&access, &access.caller_for("b"));
    assert_eq!(model.len(), 5);
    let json = |c: &Collection| serde_json::to_value(c).ok();
    let full = seen(&model, "articles").map(|c| json(c));
    assert_eq!(full, Some(json(&articles())));
    // The builder may not use the items, so every flag is off.
    assert!(rights(seen(&model, "articles"))
        .iter()
        .all(|(_, r, c, u)| !r && !c && !u));
    // The system may do everything.
    let system = model_view(&access, &Caller::system(None));
    assert_eq!(
        rights(seen(&system, "staff")),
        [row("id", true, true, true), row("email", true, true, true)]
    );
    // Someone with no grant sees nothing.
    assert!(model_view(&access, &Caller::anon()).is_empty());
}

// Closest test: `a_field_is_shown_when_any_grant_covers_its_column_with_what_it_may_do`; it reads all fields, not `any` or one by name.
#[tokio::test]
async fn any_right_counts_and_one_field_is_found_only_when_seen() {
    let r = |read, create, update| FieldRights {
        read,
        create,
        update,
    };
    let any = [
        r(false, false, false),
        r(true, false, false),
        r(false, true, false),
        r(false, false, true),
    ]
    .map(|r| r.any());
    assert_eq!(any, [false, true, true, true]);
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    let model = model_view(&access, &access.caller_for("w"));
    let a = seen(&model, "articles");
    let one = |name: &str| {
        a.and_then(|a| a.seen_field(name))
            .map(|f| f.field().field.clone())
    };
    assert_eq!(one("secret_note").as_deref(), Some("secret_note"));
    // `body` exists and the writer's grants do not cover it; `missing` does not exist.
    assert_eq!((one("body"), one("missing")), (None, None));
}
