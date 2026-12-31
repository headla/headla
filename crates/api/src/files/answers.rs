//! The answers of `GET /assets/{id}` that carry bytes, as the OpenAPI document describes them (issue #1242): binary content, in every
//! media type a file or its resized copy is sent as. Only a description: `send` builds the answer.

use headla_core::files::served_types;
use std::collections::BTreeMap;
use utoipa::openapi::content::Content;
use utoipa::openapi::response::Response;
use utoipa::openapi::schema::{KnownFormat, ObjectBuilder, SchemaFormat, Type};
use utoipa::openapi::RefOr;
use utoipa::IntoResponses;

/// The bytes of a file (200), or a part of them (206).
#[derive(Debug)]
pub struct AssetBytes;

fn binary(description: &str) -> Response {
    let mut answer = Response::new(description);
    for media in served_types() {
        let bytes = ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Binary)));
        let content = Content::new(Some(bytes));
        answer.content.insert(media.into(), RefOr::T(content));
    }
    answer
}

impl IntoResponses for AssetBytes {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        let whole = "The bytes of the file, or of its resized copy (PNG, JPEG or WebP)";
        let part = "The part of the bytes one `Range` asks for, with `Content-Range`";
        [("200", whole), ("206", part)]
            .map(|(status, text)| (status.to_string(), RefOr::T(binary(text))))
            .into()
    }
}
