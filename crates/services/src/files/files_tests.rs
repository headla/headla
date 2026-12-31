//! Tests of what the file service decides without a database: what is accepted, what the item of a new file says, and the names of copies.

use super::*;
use crate::testing::services;
use headla_core::files::png::{encode, Image};
use headla_core::files::Sniffed;
use serde_json::json;

/// A real PNG of `w` by `h` white pixels, written by the core's encoder (the sniffer's tests build the header by hand).
fn png(w: u32, h: u32) -> Vec<u8> {
    let rgba = vec![255; w as usize * h as usize * 4];
    encode(&Image {
        width: w,
        height: h,
        rgba,
    })
}

fn service(max: u64, types: &str) -> crate::Services {
    let (s, _) = services(Snapshot::default());
    let limits = Limits::from_text(Some(&max.to_string()), Some(types)).unwrap();
    s.with_files(Arc::new(Memory::default()), limits)
}

#[test]
fn a_file_is_accepted_when_it_fits_and_its_type_is_allowed_and_the_reason_is_told_when_not() {
    let s = service(100, "image/*,application/pdf");
    assert_eq!(
        s.files.accepted(&png(3, 2)).unwrap().content_type,
        "image/png"
    );
    assert!(s.files.accepted(b"%PDF-1.7 small").is_ok());
    let big = [png(3, 2), vec![0; 200]].concat();
    let e = s.files.accepted(&big).unwrap_err();
    assert_eq!(
        (e.status(), e.field_errors()[0].field.as_str()),
        (400, "file")
    );
    assert!(e.field_errors()[0].message.contains("100 bytes"));
    assert_eq!(s.files.accepted(b"").unwrap_err().status(), 400);
    assert_eq!(
        s.files.accepted(b"plain words").unwrap_err().status(),
        415,
        "text is not in the list"
    );
    assert_eq!(
        s.files.accepted(&[0, 1, 2, 3, 0xFF]).unwrap_err().status(),
        415,
        "unknown bytes"
    );
}

#[test]
fn a_picture_that_is_really_text_is_text_whatever_it_is_called() {
    let s = service(1000, "image/*");
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    assert_eq!(s.files.accepted(svg).unwrap_err().status(), 415);
}

#[test]
fn the_item_of_a_new_file_says_what_the_bytes_are_and_never_what_the_sender_said() {
    let up = Upload {
        filename: "../../etc/Holiday <photo>.PNG".into(),
        bytes: png(640, 480),
        ..Upload::default()
    };
    let found = Sniffed {
        content_type: "image/png",
        size: Some((640, 480)),
    };
    let meta = FileService::metadata(&up, &found);
    assert_eq!(meta["filename"], "Holiday photo.PNG");
    assert_eq!(meta["title"], "Holiday photo");
    assert_eq!(
        (
            meta["type"].as_str(),
            meta["width"].as_u64(),
            meta["height"].as_u64()
        ),
        (Some("image/png"), Some(640), Some(480))
    );
    assert_eq!(meta["size"], up.bytes.len());
    assert_eq!(meta["checksum"].as_str().map(str::len), Some(64));
    let titled = Upload {
        title: Some("  Cover  ".into()),
        description: Some("A cover".into()),
        ..up
    };
    let meta = FileService::metadata(&titled, &found);
    assert_eq!(
        (meta["title"].as_str(), meta["description"].as_str()),
        (Some("Cover"), Some("A cover"))
    );
    let doc = FileService::metadata(
        &Upload {
            filename: "a.pdf.bat".into(),
            bytes: b"%PDF-1".to_vec(),
            ..Upload::default()
        },
        &Sniffed {
            content_type: "application/pdf",
            size: None,
        },
    );
    assert!(doc.get("width").is_none());
    // The name fits the bytes (issue #1494), and the title is that name without its ending.
    let named = (doc["filename"].as_str(), doc["title"].as_str());
    assert_eq!(named, (Some("a.pdf.bat.pdf"), Some("a.pdf.bat")));
}

/// A project with the files collection and a role that may upload.
pub(super) fn uploads_allowed() -> Snapshot {
    let mut files = Collection {
        collection: COLLECTION.into(),
        ..Default::default()
    };
    files.fields = [vec![Field::primary_key()], definition::fields()].concat();
    Snapshot {
        collections: vec![files],
        roles: vec![crate::testing::role("uploader", false)],
        grants: vec![crate::testing::grant(
            "uploader", COLLECTION, "insert", "allow",
        )],
        ..Default::default()
    }
}

// A new test: the closest, `managing_tokens_needs_grants_and_a_token_never_grants_more_than_its_maker_has` (api_tokens_tests.rs), is
// about making tokens; this one is about what an upload refuses before a byte is kept (issue #742), with no database.
#[tokio::test]
async fn an_upload_that_would_belong_to_no_person_is_refused_with_a_reason() {
    let (s, _) = services(uploads_allowed());
    let made = s
        .api_tokens
        .create("Script", "uploader", None, &Caller::system(None))
        .await;
    let secret = made.map(|t| t.secret).unwrap_or_default();
    let token = s.auth.authenticate(Some(&secret), None).await.unwrap();
    let up = || Upload {
        filename: "a.png".into(),
        bytes: png(3, 2),
        ..Upload::default()
    };
    let said = s.files.upload(up(), &token).await.unwrap_err();
    assert_eq!(
        said.to_string(),
        "This API token was made by no person, so a file it uploads would belong to nobody. Make a token while signed in to \
         upload files with it."
    );
    let visitor = Caller {
        roles: vec!["uploader".into()],
        ..Caller::anon()
    };
    let refused = s.files.upload(up(), &visitor).await.unwrap_err();
    assert!(matches!(refused, ApiError::Forbidden), "{refused:?}");
}

// A new test: the closest, `what_cannot_be_changed` of `crates/server/tests/files_refused.rs`, is in a file that is full, and this one needs a
// field the project added (issue #1378).
#[tokio::test]
async fn a_field_the_project_added_is_changed_and_headlas_own_facts_are_not() {
    let mut project = uploads_allowed();
    let own = Field::new("alt_text", FieldType::String);
    project.collections[0].fields.push(own);
    let (s, _) = services(project);
    let sys = Caller::system(Some("ada".into()));
    let up = Upload {
        filename: "a.png".into(),
        bytes: png(3, 2),
        ..Upload::default()
    };
    let id = s.files.upload(up, &sys).await.unwrap()["id"]
        .as_i64()
        .unwrap();
    // The value of a project's field is written as it is sent; the title is cleaned.
    let body = json!({"alt_text": " A cat ", "title": " Cat "});
    let changed = s.files.update(id, &body, &sys).await.unwrap();
    assert_eq!(
        (&changed["alt_text"], &changed["title"]),
        (&json!(" A cat "), &json!("Cat"))
    );
    // The texts are cleaned: a title has an end, a description loses the spaces around it and may be emptied; what is no text is refused.
    let body = json!({"title": "t".repeat(200), "description": " A pet "});
    let changed = s.files.update(id, &body, &sys).await.unwrap();
    assert_eq!(changed["title"].as_str().map(str::len), Some(120));
    assert_eq!(changed["description"], "A pet");
    let emptied = json!({"description": null});
    let changed = s.files.update(id, &emptied, &sys).await.unwrap();
    assert!(changed["description"].is_null(), "{changed}");
    for (field, wrong) in [("title", json!(5)), ("filename", json!(null))] {
        let refused = s.files.update(id, &json!({field: wrong}), &sys).await;
        let e = refused.unwrap_err();
        assert_eq!(
            (e.status(), e.field_errors()[0].field.as_str()),
            (400, field)
        );
        assert_eq!(e.field_errors()[0].message, "Has to be text.");
    }
    for known in ["id", "type", "size", "checksum", "storage", "uploaded_by"] {
        let body = json!({"alt_text": "A dog", known: "x"});
        let e = s.files.update(id, &body, &sys).await.unwrap_err();
        assert_eq!(
            (e.status(), e.field_errors()[0].field.as_str()),
            (400, known)
        );
    }
    assert_eq!(s.files.get(id, &sys).await.unwrap()["alt_text"], " A cat ");
}

#[test]
fn a_copy_has_its_own_etag_and_another_file_has_another() {
    let (a, b) = (
        serve::etag("key1", ""),
        serve::etag("key1", "w10-h-cover-c-"),
    );
    assert_ne!(a, b);
    assert_ne!(a, serve::etag("key2", ""));
    assert_eq!(a, serve::etag("key1", ""));
    assert!(a.starts_with('"') && a.ends_with('"') && a.len() == 34);
}

#[path = "serve_tests.rs"]
mod serve_tests;

/// The help of the system fields of `files` follows the reader's language (#239), and a translation sent back is saved as
/// its English source. Closest test: `system_field_help_follows_the_language_and_typed_help_stays` in core's
/// `i18n_tests.rs`; it cannot be extended, as core does not know the `files` collection, which is made in this crate.
#[test]
fn the_help_of_every_files_field_follows_the_language_of_the_reader() {
    use headla_core::i18n::builtin::{field_help, field_help_source, help_key};
    use headla_core::model::system::field_stays;
    let fields = definition::fields();
    let words = fields
        .iter()
        .map(|f| (f.field.as_str(), f.help_text.as_str()));
    let expected = [
        ("title", "What the library shows"),
        ("filename", "The name a download is saved under"),
        ("type", "What kind of file it is, read from its content"),
        ("size", "Bytes"),
        ("width", "Pixels, for a picture"),
        ("height", "Pixels, for a picture"),
        ("checksum", "SHA-256 of the bytes"),
        ("description", ""),
        ("storage", "Where the file is stored"),
        ("uploaded_by", "Who uploaded it"),
        ("date_created", ""),
    ];
    assert_eq!(words.collect::<Vec<_>>(), expected);
    let open = fields.iter().filter(|f| !f.readonly);
    let open: Vec<_> = open.map(|f| f.field.as_str()).collect();
    assert_eq!(open, definition::EDITABLE, "a request writes only these");
    let every = std::iter::once("id").chain(fields.iter().map(|f| f.field.as_str()));
    let own = headla_core::files::OWN_FIELDS;
    assert!(every.eq(own), "the core names the fields of every file");
    // Neither a rename nor a delete takes the help away from its field (issue #1313): both are refused for every one of these.
    assert!(fields.iter().all(|f| field_stays(COLLECTION, &f.field)));
    let files = crate::testing::collection(COLLECTION, fields.clone());
    for f in fields.iter().filter(|f| !f.help_text.is_empty()) {
        let key = help_key(&files, f);
        let shown = field_help("ar", key.as_deref(), &f.help_text);
        assert_ne!(shown, f.help_text, "{}", f.field);
        let source = field_help_source(&f.help_text, &shown);
        assert_eq!(source, f.help_text, "{}", f.field);
    }
}
