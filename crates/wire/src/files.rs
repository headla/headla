//! The shape of a file (issue #3): one item of the collection `files`, as `GET /files`, `GET /files/{id}` and `POST /files` show it.

use serde::Serialize;

/// What is known about one uploaded file. The bytes are not in it: they are at `/assets/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct File {
    pub id: i64,
    /// The name a download is saved under.
    pub filename: String,
    /// What the library shows.
    pub title: Option<String>,
    /// What the bytes are (`image/png`), read from the bytes.
    #[serde(rename = "type")]
    pub file_type: String,
    /// Bytes.
    pub size: i64,
    /// Pixels, for a picture.
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub description: Option<String>,
    /// The id of the user who uploaded it.
    pub uploaded_by: Option<String>,
    pub date_created: Option<String>,
}

/// What a person may change on a file: only what is set is sent.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FileChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The fields the project added to its files, by their keys.
    #[serde(flatten)]
    pub added: serde_json::Map<String, serde_json::Value>,
}

impl File {
    /// Is it a picture the admin can draw (the types a browser shows on its own)?
    pub fn is_image(&self) -> bool {
        matches!(
            self.file_type.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        )
    }

    /// What to call it: the title, else the name.
    pub fn label(&self) -> &str {
        self.title
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(&self.filename)
    }
}

crate::json_read!(File {
    id,
    filename: default,
    title: default,
    file_type: "type",
    size: default,
    width: default,
    height: default,
    description: default,
    uploaded_by: default,
    date_created: default
});

#[cfg(test)]
mod tests {
    use super::*;

    /// What the server answered for an uploaded picture, recorded.
    const FILE: &str = r#"{"id":4,"filename":"Holiday photo.png","title":"Holiday photo","type":"image/png","size":132,"width":8,"height":4,"description":null,"uploaded_by":"3f2a","date_created":"2026-11-29T10:00:00+00:00"}"#;

    #[test]
    fn a_file_is_read_as_recorded_and_written_the_same() {
        let file: File = serde_json::from_str(FILE).unwrap();
        assert_eq!(
            (file.id, file.file_type.as_str(), file.width),
            (4, "image/png", Some(8))
        );
        assert_eq!(serde_json::to_string(&file).unwrap(), FILE);
        assert!(file.is_image());
        assert_eq!(file.label(), "Holiday photo");
    }

    #[test]
    fn a_change_sends_only_what_is_set() {
        let change = FileChange {
            title: Some("New".into()),
            ..FileChange::default()
        };
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"title":"New"}"#
        );
        assert_eq!(serde_json::to_string(&FileChange::default()).unwrap(), "{}");
        let added = [("alt_text".to_string(), "A cat".into())];
        let change = FileChange {
            added: added.into_iter().collect(),
            ..change
        };
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"title":"New","alt_text":"A cat"}"#
        );
    }

    #[test]
    fn a_file_without_a_title_is_called_by_its_name_and_a_document_is_no_picture() {
        let file: File = serde_json::from_str(
            r#"{"id":1,"filename":"a.pdf","title":" ","type":"application/pdf","size":9}"#,
        )
        .unwrap();
        assert_eq!(file.label(), "a.pdf");
        assert!(!file.is_image());
        let jpeg = File {
            file_type: "image/jpeg".into(),
            ..File::default()
        };
        assert!(jpeg.is_image());
        let gif = File {
            file_type: "image/gif".into(),
            ..File::default()
        };
        assert!(gif.is_image());
    }
}
