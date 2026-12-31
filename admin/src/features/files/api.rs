//! `/files` and `/assets`: the library's list, a change of the metadata, a delete, and the address of the bytes of a file.

use crate::api::typed::{ask_refused, bare, read_counted, send_refused};
use crate::api::Refused;
use crate::app::state::AppState;
use headla_wire::files::{File, FileChange};

/// How many files a page of the library shows.
pub const PAGE: usize = 24;

/// One page of files, the newest first, and how many match `search` (empty: all).
pub async fn page(
    st: AppState,
    search: &str,
    images_only: bool,
    limit: usize,
    offset: usize,
) -> Result<(Vec<File>, usize), String> {
    let mut path =
        format!("/files?sort=-date_created&limit={limit}&offset={offset}&count=matching");
    if images_only {
        path.push_str("&filter[type][_starts_with]=image%2F");
    }
    path.push_str(&crate::api::search_param(search));
    let (files, count): (Vec<File>, _) = read_counted(st, &path).await?;
    Ok((
        files,
        usize::try_from(count.matching.unwrap_or(0)).unwrap_or(usize::MAX),
    ))
}

/// One file's metadata, or the refusal with its code (a file that is not there is `RESOURCE_NOT_FOUND`).
pub async fn get(st: AppState, id: i64) -> Result<File, Refused> {
    ask_refused(st, &format!("/files/{id}")).await
}

/// Change what a person may change of a file; the file as it is now. A refusal says what is wrong with each field.
pub async fn change(st: AppState, id: i64, change: &FileChange) -> Result<File, Refused> {
    send_refused(st, "PATCH", &format!("/files/{id}"), change).await
}

/// Delete a file, with its bytes and resized copies.
pub async fn remove(st: AppState, id: i64) -> Result<(), String> {
    bare(st, "DELETE", &format!("/files/{id}")).await
}

/// The address of the bytes of file `id`: `width` pixels across when it is above 0, as it is otherwise. The server decides which pictures it can
/// resize (its codecs, issue #287): it sends another kind as it is.
pub fn asset_path(id: i64, width: u32) -> String {
    if width > 0 {
        format!("/assets/{id}?width={width}")
    } else {
        format!("/assets/{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_asked_for_at_a_width_only_when_one_is_given() {
        assert_eq!(asset_path(4, 240), "/assets/4?width=240");
        assert_eq!(asset_path(4, 0), "/assets/4");
    }
}
