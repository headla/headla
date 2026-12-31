//! Calls that carry bytes (issue #3): the upload of a file as `multipart/form-data`, and the bytes of an asset. They send the bearer token and
//! renew it once when it has expired, like the calls that carry JSON.

use super::client::{authorized, problem};
use super::faults::{unreached, unreadable};
use super::renewal::renew;
use crate::app::state::AppState;
use crate::i18n::t;
use crate::platform::blob::with_bytes;
use gloo_net::http::Request;
use headla_core::files::multipart;
use headla_wire::answer;
use headla_wire::files::File;
use headla_wire::read::Field;
use serde_json::Value;

/// The bytes of an asset and the type the server says they have.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// One request: (status, body, content type).
async fn once(
    path: &str,
    upload: Option<&(String, Vec<u8>)>,
    token: Option<&str>,
) -> Result<(u16, Vec<u8>, String), String> {
    let b = authorized(
        match upload {
            Some(_) => Request::post(path),
            None => Request::get(path),
        },
        token,
    );
    let sent = match upload {
        Some((kind, body)) => {
            with_bytes(b.header("Content-Type", kind), body)?
                .send()
                .await
        }
        None => b.send().await,
    };
    let resp = sent.map_err(unreached)?;
    let (status, kind) = (
        resp.status(),
        resp.headers().get("content-type").unwrap_or_default(),
    );
    let bytes = resp.binary().await.map_err(|e| e.to_string())?;
    Ok((status, bytes, kind))
}

/// The message of a problem answer (the text of its `detail`).
fn refused(bytes: &[u8]) -> String {
    let v: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
    problem(&v).1
}

/// A request that renews an expired token once: (status, body, content type), whatever the status is.
async fn call(
    st: AppState,
    path: &str,
    upload: Option<&(String, Vec<u8>)>,
) -> Result<(u16, Vec<u8>, String), String> {
    let session = st.token();
    let token = session.as_ref().map(|s| s.access_token.as_str());
    let mut answer = once(path, upload, token).await?;
    if answer.0 == 401 {
        if let Some(old) = session {
            let Some(fresh) = renew(st, &old).await? else {
                return Err(t!("api-client-session-ended"));
            };
            answer = once(path, upload, Some(&fresh.access_token)).await?;
        }
    }
    Ok(answer)
}

/// The bytes of an answer and their type, or the message of a refusal.
fn accepted((status, bytes, content_type): (u16, Vec<u8>, String)) -> Result<Asset, String> {
    if status >= 400 {
        return Err(refused(&bytes));
    }
    Ok(Asset {
        bytes,
        content_type,
    })
}

/// Does this status say that the server will not resize this picture (too many bytes, too many pixels, or pixels it cannot read)? The
/// original can still be sent, and the browser may draw it.
fn not_resized(status: u16) -> bool {
    matches!(status, 400 | 415)
}

/// Upload a file: the metadata the server made for it.
pub async fn upload(st: AppState, filename: &str, bytes: &[u8]) -> Result<File, String> {
    let made = accepted(call(st, "/files", Some(&multipart(filename, bytes))).await?)?;
    let v: Value = serde_json::from_slice(&made.bytes).map_err(|e| e.to_string())?;
    let (data, _) = answer::open(&v).map_err(unreadable)?;
    File::read(Some(&data)).map_err(unreadable)
}

/// The bytes at `path` (an `/assets/...` address) and their type.
pub async fn asset(st: AppState, path: &str) -> Result<Asset, String> {
    accepted(call(st, path, None).await?)
}

/// The picture at `resized`, or the one at `original` when the server will not resize it (issue #287: a camera photo can be too large).
pub async fn picture(st: AppState, resized: &str, original: &str) -> Result<Asset, String> {
    let mut answer = call(st, resized, None).await?;
    if resized != original && not_resized(answer.0) {
        answer = call(st, original, None).await?;
    }
    accepted(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refused_resize_asks_for_the_original() {
        assert!(not_resized(400) && not_resized(415));
        for other in [200, 304, 401, 403, 404, 500, 503] {
            assert!(!not_resized(other), "{other}");
        }
    }
}
