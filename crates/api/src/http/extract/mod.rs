//! Typed extractors: the caller, a JSON body, the items query and the reader's language. Bad input is
//! answered with the API's own 400 before any handler code runs.

mod address;
mod caller;
mod json;
mod language;
mod query;
mod whole;

pub use address::{header_lines, ToldOnce};
pub use caller::{bearer_token, Auth, ClientOrigin, MaybeAuth, SetupAuth};
pub(crate) use caller::{known_caller, name_actor};
pub use json::{is_json, JsonBody, OptionalJson};
pub use language::{language_of, Lang};
pub use query::{
    pairs, CursorParams, ExportQuery, ExportQueryParams, ItemQuery, ItemQueryParams, PageParams,
    RawQuery, SortParams,
};

pub(crate) use whole::{few_fields, whole, NotRead, Reading};

use crate::http::error::ApiError;
use headla_core::ApiError as CoreError;

/// A path id that isn't a whole number means "no such item" (404, like a missing one).
pub fn parse_id(s: &str) -> Result<i64, ApiError> {
    s.parse::<i64>()
        .map_err(|_| ApiError(CoreError::not_found("Item not found.")))
}
