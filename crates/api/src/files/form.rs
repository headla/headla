//! The form of `POST /files`, read a piece at a time: no field is larger than its limit, and what is held of all uploads together stays within the
//! budget of the file service (issue #1489).

use axum::body::Body;
use axum::extract::multipart::Field;
use axum::extract::{Multipart, Request};
use headla_core::ApiError;
use headla_services::files::{Ahead, Share, Upload};

/// The most bytes of a text field of the upload form (a title, a description).
const MOST_TEXT: u64 = 8 * 1024;
/// The most fields of the upload form.
const MOST_FIELDS: usize = 8;

/// What is said of a form that cannot be read, or that holds something else.
const BAD_FORM: &str =
    "The upload has to be multipart/form-data with the file in the field \"file\".";

/// The request with a body that ends when no form is found in it. The handler says through the [`Ahead`] of the request what it found.
pub async fn watch(mut req: Request) -> Request {
    let ahead = Ahead::default();
    req.extensions_mut().insert(ahead.clone());
    req.map(|body| Body::from_stream(ahead.of(body.into_data_stream())))
}

/// A form that is being read, with the room its bytes take.
pub struct Form {
    pub ahead: Ahead,
    pub share: Share,
}

impl Form {
    /// The bytes of one field, stopping with the error `(name, message)` as soon as they are more than `most`.
    async fn bytes_of(
        &mut self,
        mut field: Field<'_>,
        most: u64,
        (name, message): (&str, String),
    ) -> Result<Vec<u8>, ApiError> {
        let mut out = Vec::new();
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|_| ApiError::invalid_payload(BAD_FORM))?
        {
            self.ahead.found();
            if out.len() as u64 + chunk.len() as u64 > most {
                return Err(ApiError::field(name, message));
            }
            self.share.add(&mut out, &chunk, most).await?;
        }
        Ok(out)
    }

    /// The text of one field; None when it says nothing.
    async fn text_of(&mut self, field: Field<'_>, name: &str) -> Result<Option<String>, ApiError> {
        let message = format!("The text is longer than the {MOST_TEXT} bytes this field can have.");
        let bytes = self.bytes_of(field, MOST_TEXT, (name, message)).await?;
        let text = String::from_utf8(bytes).ok();
        let text = text.map(|t| t.trim().to_string());
        Ok(text.filter(|t| !t.is_empty()))
    }

    /// The file, of at most `most` bytes, and the optional `title` and `description` of the form.
    pub async fn read(mut self, mut form: Multipart, most: u64) -> Result<Upload, ApiError> {
        let mut up = Upload::default();
        let mut found = false;
        for _ in 0..MOST_FIELDS {
            let Some(field) = form
                .next_field()
                .await
                .map_err(|_| ApiError::invalid_payload(BAD_FORM))?
            else {
                break;
            };
            self.ahead.found();
            match field.name().unwrap_or("") {
                "file" if !found => {
                    up.filename = field.file_name().unwrap_or("file").to_string();
                    let message =
                        format!("The file is larger than the {most} bytes this project accepts.");
                    up.bytes = self.bytes_of(field, most, ("file", message)).await?;
                    found = true;
                }
                "title" => up.title = self.text_of(field, "title").await?,
                "description" => up.description = self.text_of(field, "description").await?,
                _ => return Err(ApiError::invalid_payload(BAD_FORM)),
            }
        }
        up.share = Some(self.share);
        found
            .then_some(up)
            .ok_or_else(|| ApiError::field("file", "Send the file in the field \"file\"."))
    }
}
