//! Tests of files written through a relation field: a change keeps the name and the texts as a change of the file itself does (issue #1626), and a new
//! file is refused, because only an upload brings its bytes (issue #1699). A file of its own: the closest tests, in `one_to_one_tests.rs` and `relation_writes_tests.rs`, write the same two kinds of field, but
//! their worlds have no files, and their fixtures are shared by tests that count every row and read.

use crate::files::{definition, COLLECTION};
use crate::items::relation_world::{linked_values, open, rows_of};
use crate::testing::{role, services, Fakes};
use crate::Services;
use headla_core::model::relations;
use headla_core::*;
use serde_json::{json, Value};

/// Field `name` of the relation kind `kind` to `related`.
fn relation(kind: &str, name: &str, related: &str) -> Field {
    relations::kind(kind).unwrap().define(name, related)
}

/// What a visitor may do in [`world`]: use files (read, link and upload them), but not change one.
fn uses_files() -> Vec<Grant> {
    [
        open("select", &["posts", COLLECTION, "posts_files"]),
        open("update", &["posts"]),
        open("insert", &[COLLECTION, "posts_files"]),
        open("delete", &["posts_files"]),
    ]
    .concat()
}

/// The collections of [`world`]: posts, files, and the junction between a post and its attachments.
fn collections() -> Vec<Collection> {
    let mut pictures = relation("o2m", "pictures", COLLECTION);
    pictures.related_field = Some("post".into());
    let mut cover = relation("o2o", "cover", COLLECTION);
    cover.required = false;
    let mut attachments = relation("m2m", "attachments", COLLECTION);
    attachments.junction_collection = Some("posts_files".into());
    attachments.junction_field = Some("posts_id".into());
    attachments.related_field = Some("files_id".into());
    let posts = Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("filename", FieldType::String),
            cover,
            pictures,
            attachments,
        ],
        ..Default::default()
    };
    let mut files = Collection {
        collection: COLLECTION.into(),
        ..Default::default()
    };
    let mut story = relation("o2o-inverse", "story", "posts");
    story.related_field = Some("cover".into());
    let own = [
        Field::primary_key(),
        relation("m2o", "post", "posts"),
        story,
    ];
    files.fields = [own.to_vec(), definition::fields()].concat();
    let links = Collection {
        collection: "posts_files".into(),
        fields: vec![
            Field::primary_key(),
            relation("m2o", "posts_id", "posts"),
            relation("m2o", "files_id", COLLECTION),
        ],
        ..Default::default()
    };
    vec![posts, files, links]
}

/// Posts with one cover (a one-to-one), a list of pictures and attachments (many-to-many), all files, and one post that has none.
async fn world() -> (Services, Fakes) {
    world_with(uses_files()).await
}

/// [`world`] where a visitor holds `grants`.
async fn world_with(grants: Vec<Grant>) -> (Services, Fakes) {
    let (s, f) = services(Snapshot {
        collections: collections(),
        roles: vec![role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    });
    for kind in ["image/png", "text/plain", "application/pdf"] {
        let file = json!({"filename": "old", "title": "Old", "type": kind});
        s.items.create(COLLECTION, &file, &sys()).await.unwrap();
    }
    let post = json!({"filename": "post.exe"});
    s.items.create("posts", &post, &sys()).await.unwrap();
    f.items.target_reads.lock().unwrap().clear();
    (s, f)
}

fn sys() -> Caller {
    Caller::system(None)
}

/// Write `data` to the post.
async fn write(s: &Services, data: Value) -> ApiResult<()> {
    let post = Key::Number(1);
    s.items.update("posts", post, &data, &sys()).await
}

/// `field` of file `id`.
async fn kept(s: &Services, id: i64, field: &str) -> Value {
    let q = Query::default();
    let file = s.items.get(COLLECTION, id.into(), &q, &sys()).await;
    file.unwrap()[field].clone()
}

#[tokio::test]
async fn a_file_changed_through_a_relation_field_gets_a_clean_name_that_fits_its_type() {
    let (s, f) = world().await;
    let cover = json!({"id": 1, "filename": "../x.exe", "title": " Cat "});
    write(&s, json!({ "cover": cover })).await.unwrap();
    assert_eq!(kept(&s, 1, "filename").await, "x.exe.png");
    assert_eq!(kept(&s, 1, "title").await, "Cat");

    // The types of a list of files are read at once, for the files that get a name only.
    f.items.target_reads.lock().unwrap().clear();
    let update = json!([
        {"id": 1, "title": "Dog"},
        {"id": 2, "filename": "a.bat"},
        {"id": 3, "filename": "b.PDF"},
    ]);
    let list = json!({"pictures": {"update": update}});
    write(&s, list).await.unwrap();
    assert_eq!(kept(&s, 1, "title").await, "Dog");
    assert_eq!(kept(&s, 1, "filename").await, "x.exe.png");
    assert_eq!(kept(&s, 2, "filename").await, "a.bat.txt");
    assert_eq!(kept(&s, 3, "filename").await, "b.PDF");
    assert_eq!(*f.items.target_reads.lock().unwrap(), ["files [2, 3]"]);
}

#[tokio::test]
async fn what_headla_knows_from_the_bytes_is_not_written_through_a_relation_field() {
    let (s, f) = world().await;
    let file = json!({"id": 1, "type": "text/html"});
    for data in [
        json!({ "cover": file }),
        json!({"pictures": {"update": [file]}}),
    ] {
        let e = write(&s, data.clone()).await.unwrap_err();
        let field = e.field_errors()[0].field.clone();
        assert_eq!((e.status(), field.as_str()), (400, "type"), "{data}");
    }
    assert_eq!(kept(&s, 1, "type").await, "image/png");
    // A file that is not there is refused in the same words whether its name changes or not.
    let mut said = vec![];
    for change in [
        json!({"id": 9, "filename": "a"}),
        json!({"id": 9, "title": "a"}),
    ] {
        let refused = write(&s, json!({"pictures": {"update": [change]}})).await;
        said.push(refused.unwrap_err().to_string());
    }
    assert_eq!(said[0], said[1]);
    assert_eq!(rows_of(&f, COLLECTION), 3);
}

#[tokio::test]
async fn a_new_file_is_refused_through_every_relation_field_and_nothing_is_saved() {
    let (s, f) = world().await;
    let visitor = Caller::anon();
    let new = json!({"filename": "a.png", "title": "New"});
    let known = json!({"filename": "a.png", "type": "image/png"});
    for (field, value) in [
        ("cover", new.clone()),
        ("cover", known),
        ("pictures", json!({ "create": [new] })),
        ("attachments", json!({ "create": [new] })),
        // A list that also links a file links none.
        ("attachments", json!({"create": [new], "link": [1]})),
    ] {
        let data = json!({"filename": "never", field: value});
        let post = Key::Number(1);
        let refused = [
            write(&s, data.clone()).await.unwrap_err(),
            s.items.create("posts", &data, &sys()).await.unwrap_err(),
            (s.items.update("posts", post, &data, &visitor).await).unwrap_err(),
        ];
        for e in refused {
            let said = &e.field_errors()[0];
            assert_eq!((e.status(), said.field.as_str()), (400, field), "{data}");
            assert_eq!(
                said.message, "Upload the file first, then link its id.",
                "{data}"
            );
        }
    }
    let rows = ["posts", COLLECTION, "posts_files"].map(|coll| rows_of(&f, coll));
    assert_eq!(rows, [1, 3, 0]);
    let (q, who) = (Query::default(), sys());
    let post = s.items.get("posts", Key::Number(1), &q, &who).await;
    assert_eq!(post.unwrap()["filename"], "post.exe");
}

// The closest test is the one above; it cannot be extended, because its visitor may add files, and the grants belong to the whole world.
#[tokio::test]
async fn a_caller_who_may_not_add_files_is_not_told_how_they_are_made() {
    let adds_files = |g: &Grant| g.collection == COLLECTION && g.privilege == "insert";
    let grants = uses_files().into_iter().filter(|g| !adds_files(g));
    let (s, _) = world_with(grants.collect()).await;
    let data = json!({"cover": {"filename": "a.png"}});
    let visitor = Caller::anon();
    let done = s.items.update("posts", Key::Number(1), &data, &visitor);
    let refused = done.await.unwrap_err();
    assert_eq!((refused.status(), refused.field_errors().len()), (403, 0));
}

#[tokio::test]
async fn an_item_of_another_collection_is_written_through_a_file_as_it_was_sent() {
    let (s, _) = world().await;
    let post = |id: i64| {
        let (q, who) = (Query::default(), sys());
        let s = &s;
        async move { s.items.get("posts", id.into(), &q, &who).await.unwrap() }
    };
    for (file, story, id) in [
        (1, json!({"id": 1, "filename": " y.exe "}), 1),
        (2, json!({"filename": " y.exe "}), 2),
    ] {
        let change = json!({ "story": story });
        let who = sys();
        let done = s.items.update(COLLECTION, file.into(), &change, &who);
        done.await.unwrap();
        assert_eq!(post(id).await["filename"], " y.exe ");
    }
}

// The closest test is the first one of this file; it cannot be extended, because it writes as the system caller, whom no right holds back.
#[tokio::test]
async fn a_caller_who_may_not_change_files_still_links_and_unlinks_them() {
    let (s, _) = world().await;
    let post = Key::Number(1);
    let visitor = Caller::anon();
    for (links, titles) in [
        (json!([1, 2]), vec!["Old", "Old"]),
        (json!([2]), vec!["Old"]),
        (json!([]), vec![]),
    ] {
        let data = json!({ "attachments": links });
        let done = s.items.update("posts", post, &data, &visitor).await;
        done.unwrap_or_else(|e| panic!("{data}: {e}"));
        let held = linked_values(&s, post, "attachments", "title").await;
        assert_eq!(held, titles, "{data}");
    }
    // To change a file, the right to change files is still needed.
    for field in ["attachments", "pictures"] {
        let change = json!({ field: {"update": [{"id": 1, "title": "Never"}]}});
        let refused = s.items.update("posts", post, &change, &visitor).await;
        assert_eq!(refused.unwrap_err().status(), 403, "{field}");
    }
    assert_eq!(kept(&s, 1, "title").await, "Old");
}
