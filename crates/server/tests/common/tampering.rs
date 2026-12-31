//! ID tampering with a positive control (issues #579, #746): a target first shows that the caller reaches its own object
//! (200, and the answer is that object: its `id`, or for an asset its bytes), then that another person's object answers
//! exactly like an ID that does not exist. Without the first step a route that fails for every ID would pass, because the
//! other object and the missing one would both answer 404; without the `id` a route that answers some other object would.
//!
//! Only `files.rs` declares this module, so its own tests run once and not in every test binary that uses `common`.

#![allow(dead_code)]

use crate::common::uploads::get_asset;
use crate::common::Services;
use serde_json::Value;
use std::future::Future;

/// What a caller sees of one answer: the status and the body, byte for byte.
pub type Seen = (u16, Vec<u8>);

/// The routes that take the ID of a file: its metadata and its bytes (`/items/files/{id}` is refused for everyone, issue #1378).
pub const FILE_TARGETS: [&str; 2] = ["/files/{id}", "/assets/{id}"];

/// The three IDs a target is tried with: the caller's own object, another person's, and one that never existed.
#[derive(Clone, Copy)]
pub struct Ids {
    pub own: i64,
    pub other: i64,
    pub missing: i64,
}

impl Ids {
    /// The caller's own object and another person's; the missing ID is far above both, so no object has it.
    pub fn of(own: i64, other: i64) -> Self {
        let missing = own.max(other) + 1_000_000;
        Ids {
            own,
            other,
            missing,
        }
    }
}

/// Tries `target` (a path with `{id}`) through `probe`, which answers a path; `own_bytes` are the bytes of the caller's own
/// file. Returns what is wrong, if anything.
pub async fn check_target<F, Fut>(
    probe: F,
    target: &str,
    ids: Ids,
    own_bytes: &[u8],
) -> Result<(), String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Seen>,
{
    let at = |id: i64| target.replace("{id}", &id.to_string());
    is_own(target, ids.own, own_bytes, probe(at(ids.own)).await)?;
    let other = as_target(target, &at(ids.other), probe(at(ids.other)).await);
    let missing = as_target(target, &at(ids.missing), probe(at(ids.missing)).await);
    if other != missing {
        return Err(format!(
            "{target}: another person's object answered {other:?}, a missing one {missing:?}"
        ));
    }
    Ok(())
}

/// The positive control: the answer for the caller's own object is 200 and is that object, by its bytes on `/assets`
/// and by the `id` in its data on the other targets.
fn is_own(target: &str, own: i64, own_bytes: &[u8], (status, body): Seen) -> Result<(), String> {
    let failed = format!("{target}: the positive control failed");
    if status != 200 {
        return Err(format!(
            "{failed}, the caller's own object answered {status}"
        ));
    }
    if target.starts_with("/assets/") {
        return match body == own_bytes {
            true => Ok(()),
            false => Err(format!("{failed}, the bytes are not the caller's own file")),
        };
    }
    let id = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v["data"]["id"].as_i64());
    match id == Some(own) {
        true => Ok(()),
        false => Err(format!("{failed}, the answer is object {id:?}, not {own}")),
    }
}

/// The answer to `path` with the path itself (a problem's `instance` echoes it) written as `target`, so two answers that
/// differ only in the ID that was asked for are equal.
fn as_target(target: &str, path: &str, (status, body): Seen) -> (u16, String) {
    let echoed = format!("\"{path}\"");
    let text = String::from_utf8_lossy(&body).replace(&echoed, &format!("\"{target}\""));
    (status, text)
}

/// The real probe: a GET of `path` by the holder of `token` (none for an anonymous caller), through the whole app.
pub async fn get_seen(s: &Services, token: Option<&str>, path: String) -> Seen {
    let raw = get_asset(s, token, &path, &[]).await;
    (raw.status, raw.bytes)
}

/// Every file target for the holder of `token` (none: anonymous): each must pass `check_target`, or the test fails with
/// every fault.
pub async fn file_targets_hold(s: &Services, token: Option<&str>, ids: Ids, own_bytes: &[u8]) {
    let mut faults = Vec::new();
    for target in FILE_TARGETS {
        let probe = |path: String| get_seen(s, token, path);
        if let Err(fault) = check_target(probe, target, ids, own_bytes).await {
            faults.push(fault);
        }
    }
    assert!(faults.is_empty(), "ID tampering on files: {faults:?}");
}

/// Issue #769: a caller with no grant on files is refused on `target` for every ID (none answers below 400), and the
/// refusal is the same for a file that exists (`own` and `other` here are both files the caller may not read) and for one
/// that never existed. Returns what is wrong, if anything.
pub async fn check_refused<Fut: Future<Output = Seen>>(
    probe: impl Fn(String) -> Fut,
    target: &str,
    ids: Ids,
) -> Result<(), String> {
    let mut seen = Vec::new();
    for id in [ids.own, ids.other, ids.missing] {
        let path = target.replace("{id}", &id.to_string());
        seen.push(as_target(target, &path, probe(path.clone()).await));
    }
    if seen.iter().any(|(status, _)| *status < 400) {
        return Err(format!(
            "{target}: a caller with no grant was not refused: {seen:?}"
        ));
    }
    match seen.windows(2).all(|pair| pair[0] == pair[1]) {
        true => Ok(()),
        false => Err(format!("{target}: the refusals differ by ID: {seen:?}")),
    }
}

/// Every file target refuses the holder of `token` (none: anonymous): each must pass `check_refused`, or the test fails
/// with every fault.
pub async fn file_targets_refuse(s: &Services, token: Option<&str>, ids: Ids) {
    let mut faults = Vec::new();
    for target in FILE_TARGETS {
        let refused = check_refused(|path| get_seen(s, token, path), target, ids).await;
        faults.extend(refused.err());
    }
    assert!(faults.is_empty(), "files without a grant: {faults:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a working route answers for file `id` on `target`: its bytes on `/assets`, its record elsewhere.
    fn file(target: &str, id: i64) -> Seen {
        match target.starts_with("/assets/") {
            true => (200, format!("bytes of file {id}").into_bytes()),
            false => (200, format!("{{\"data\":{{\"id\":{id}}}}}").into_bytes()),
        }
    }

    /// A route double that answers by the ID at the end of the path: `own` for 1 (the caller's file), `other` for 2
    /// (another person's), and every other ID is missing.
    fn route_double(own: Seen, other: Seen) -> impl Fn(String) -> std::future::Ready<Seen> {
        move |path: String| {
            let gone = (404, b"File not found.".to_vec());
            std::future::ready(match path.rsplit('/').next() {
                Some("1") => own.clone(),
                Some("2") => other.clone(),
                _ => gone,
            })
        }
    }

    /// Issues #579 and #746: the check of each file target fails for a route that is broken (every ID answers 404), for
    /// one that answers another file for the caller's own ID, and for one that leaks another person's file; it passes for
    /// a route that keeps that file hidden. The refusal check (issue #769) passes only when every ID is refused alike: it
    /// fails for a route that answers a file, and for one whose refusal of an existing file differs from a missing one.
    #[tokio::test]
    async fn the_id_tampering_check_of_files_fails_for_a_broken_or_leaking_route() {
        let (ids, gone) = (Ids::of(1, 2), (404, b"File not found.".to_vec()));
        let own_bytes = b"bytes of file 1";
        for target in FILE_TARGETS {
            let check = |own: Seen, other: Seen| {
                check_target(route_double(own, other), target, ids, own_bytes)
            };
            let broken = check(gone.clone(), gone.clone()).await;
            assert!(broken.unwrap_err().contains("positive control"), "{target}");
            let swapped = check(file(target, 2), gone.clone()).await;
            assert!(
                swapped.unwrap_err().contains("positive control"),
                "{target}"
            );
            let leaks = check(file(target, 1), file(target, 2)).await;
            assert!(leaks.unwrap_err().contains("another person's"), "{target}");
            let hidden = check(file(target, 1), gone.clone()).await;
            assert_eq!(hidden, Ok(()), "{target}");
            let refused =
                |own: Seen, other: Seen| check_refused(route_double(own, other), target, ids);
            assert_eq!(
                refused(gone.clone(), gone.clone()).await,
                Ok(()),
                "{target}"
            );
            let denied = (403, b"No permission.".to_vec());
            let differs = refused(denied.clone(), denied).await;
            assert!(differs.unwrap_err().contains("differ by ID"), "{target}");
            let answered = refused(file(target, 1), gone.clone()).await;
            assert!(answered.unwrap_err().contains("not refused"), "{target}");
        }
    }
}
