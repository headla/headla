//! Writing an object into an S3-compatible store: always, or only when there is no such object (issue #1863), which the store checks itself
//! (`If-None-Match: *`), so of several writers at the same time one is told that the object is its own.

use super::s3::{failed, MOST_PAGE, S3};
use headla_core::ApiResult;

impl S3 {
    /// Write `bytes` under `key`, with the header `condition`: the status of the answer.
    async fn sent(
        &self,
        key: &str,
        bytes: Vec<u8>,
        condition: Option<(&str, String)>,
    ) -> ApiResult<u16> {
        let name = self.object(key)?;
        let sent = (bytes, condition);
        let answer = self.call("PUT", &name, &[], sent, MOST_PAGE).await?;
        Ok(answer.status.as_u16())
    }

    pub(super) async fn write(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        match self.sent(key, bytes, None).await? {
            200..=299 => Ok(()),
            other => Err(failed("put", Some(other))),
        }
    }

    /// [`write`](Self::write) when there is no such object; false when there is one.
    pub(super) async fn write_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        let none = Some(("if-none-match", "*".to_string()));
        match self.sent(key, bytes.clone(), none).await? {
            200..=299 => Ok(true),
            // There is an object (412), or somebody else writes it at this moment (409).
            409 | 412 => Ok(false),
            // A store that does not know the condition.
            501 => self.write(key, bytes).await.map(|()| true),
            other => Err(failed("put", Some(other))),
        }
    }
}
