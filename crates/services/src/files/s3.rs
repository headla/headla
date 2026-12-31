//! S3-compatible storage (issue #290): the bytes of the files in a bucket of S3, MinIO, R2 or any store that speaks the S3 API, so several
//! servers, or a server that can lose its disk, share them. Every request goes through the one client of `headla-net` and carries an AWS
//! Signature Version 4 (`headla_net::sigv4`). A store of AWS (`*.amazonaws.com`) is addressed by host (`<bucket>.s3.<region>.amazonaws.com`),
//! any other, and a bucket with a dot in its name (the certificate of AWS covers one label only), by path (`<endpoint>/<bucket>/<key>`),
//! which MinIO and R2 take. How much of an answer is read is in `s3_bound`: an object up to the size that same answer gives (never up to the upload
//! limit of today, which may have been lowered since) and never more than its caller takes, a part of one up to the part asked for (`Range`), also when the
//! store sends the whole object, and a listing (`s3_list`) up to a few MiB. A failure is logged with its status and answered as a plain internal error, so a client never sees why; the secret is never logged or
//! printed. Every object Headla writes, reads, lists or deletes is
//! named `<prefix><key>` (the prefix is a setting, `headla/` by default), so a bucket shared with other software, or with another project under
//! a prefix of its own, keeps their objects out of reach of the sweep.

use super::s3_bound::{length, part_start, Most};
use super::s3_endpoint::{bucket_fault, query_text, split_endpoint};
pub use super::s3_endpoint::{prefix_of, S3Settings};
use super::s3_list::{Object, MOST_COPY_PAGES, MOST_PAGES};
use super::storage::{valid_key, Kept, Storage};
use super::unkept;
use crate::shared::clock::now_secs;
use async_trait::async_trait;
use headla_core::net::hosts::OutboundHosts;
use headla_core::*;
use headla_net::sigv4::{amz_date, authorization, sha256_hex, uri_encode, Keys, Request};
use headla_net::{Client, Response};
use std::time::Duration;

/// The most bytes of an answer that is not an object (a page of the listing holds at most 1000 keys, some 300 KiB).
pub(super) const MOST_PAGE: Most = Most::Bytes(8 * 1024 * 1024);
/// The longest one request may take.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Files kept in a bucket of an S3-compatible store.
pub struct S3 {
    settings: S3Settings,
    /// `https://` or `http://`.
    scheme: String,
    /// The host (and port) requests go to and sign.
    host: String,
    /// The bucket is in the host name, not the path.
    by_host: bool,
    /// The largest object that is read from its first byte on for a part of it, from a store that ignores `Range`.
    most_whole: u64,
    client: Client,
}

crate::opaque_debug!(S3);

pub(super) fn failed(what: &str, status: Option<u16>) -> ApiError {
    tracing::error!(what, status = ?status, "the file store failed");
    ApiError::internal("the file store failed")
}

impl S3 {
    /// The driver for `settings`, or why the endpoint cannot be one.
    pub fn new(settings: &S3Settings) -> Result<S3, String> {
        let (scheme, host) = split_endpoint(&settings.endpoint)?;
        if let Some(fault) = bucket_fault(&settings.bucket) {
            return Err(fault);
        }
        let by_host = host.ends_with(".amazonaws.com") && !settings.bucket.contains('.');
        let host = if by_host {
            format!("{}.{host}", settings.bucket)
        } else {
            host
        };
        // The operator names the store in a variable of its own, so it needs no place in the list of hosts.
        let client = Client::new(OutboundHosts::only(&format!("{scheme}://{host}")));
        Ok(S3 {
            settings: settings.clone(),
            scheme,
            host,
            by_host,
            // The largest copy of a picture that Headla makes is always read, however low the limit of an upload is.
            most_whole: settings.max_bytes.max(unkept::MOST_BYTES),
            client,
        })
    }

    /// The address of `key` (empty: the bucket), the host it is sent to and the path that is signed.
    pub fn address(&self, key: &str) -> (String, String, String) {
        let key = uri_encode(key, false);
        let path = if self.by_host {
            format!("/{key}")
        } else {
            format!("/{}/{key}", uri_encode(&self.settings.bucket, true))
        };
        let url = format!("{}://{}{path}", self.scheme, self.host);
        (url, self.host.clone(), path)
    }

    /// One signed request; `extra` (a header of its own, such as `Range`) is signed with the rest.
    pub(super) async fn call(
        &self,
        method: &str,
        key: &str,
        query: &[(String, String)],
        (body, extra): (Vec<u8>, Option<(&str, String)>),
        most: Most,
    ) -> ApiResult<Response> {
        let (mut url, host, path) = self.address(key);
        let hash = sha256_hex(&body);
        let when = amz_date(now_secs() as i64);
        let mut headers = vec![
            ("host".to_string(), host),
            ("x-amz-content-sha256".to_string(), hash.clone()),
            ("x-amz-date".to_string(), when.clone()),
        ];
        headers.extend(extra.map(|(name, value)| (name.to_string(), value)));
        let keys = Keys {
            access_key: &self.settings.access_key,
            secret_key: &self.settings.secret_key,
            region: &self.settings.region,
        };
        let request = Request {
            method,
            path: &path,
            query,
            headers: &headers,
            payload_hash: &hash,
        };
        let mut sent: Vec<(&str, String)> = headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        sent.push(("authorization", authorization(&keys, &when, &request)));
        if !query.is_empty() {
            url = format!("{url}?{}", query_text(query));
        }
        let most = |status, headers: &_| most.of(status, headers);
        let answer = self.client.send_within(method, &url, &sent, body, most);
        match tokio::time::timeout(TIMEOUT, answer).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(e)) => {
                tracing::error!(error = ?e, "the file store cannot be reached");
                Err(ApiError::internal("the file store failed"))
            }
            Err(_) => Err(failed("no answer in time", None)),
        }
    }

    /// The copies of the object `name`. A name that Headla never writes is not its object, and a path in it (`..`) could lead a proxy to
    /// another one: it is left alone, as in the list of all keys.
    async fn copies_of(&self, name: &str) -> ApiResult<Vec<String>> {
        let listed = self.list(&format!("{name}."), MOST_COPY_PAGES).await?;
        let ours = |copy: &String| copy.strip_prefix(self.prefix()).is_some_and(valid_key);
        Ok(listed
            .into_iter()
            .map(|(copy, _)| copy)
            .filter(ours)
            .collect())
    }

    /// Delete the copies of the object `name` that are listed now.
    async fn delete_copies(&self, name: &str) -> ApiResult<()> {
        for copy in self.copies_of(name).await? {
            self.delete(&copy).await?;
        }
        Ok(())
    }

    async fn delete(&self, key: &str) -> ApiResult<()> {
        let answer = self
            .call("DELETE", key, &[], (vec![], None), MOST_PAGE)
            .await?;
        match answer.status.as_u16() {
            200 | 204 | 404 => Ok(()),
            _ => Err(failed("delete", Some(answer.status.as_u16()))),
        }
    }

    /// The prefix of every object Headla keeps in the bucket; nothing outside it is listed, read or deleted.
    fn prefix(&self) -> &str {
        &self.settings.prefix
    }

    /// The name in the bucket of the object kept under `key`.
    pub(super) fn object(&self, key: &str) -> ApiResult<String> {
        if valid_key(key) {
            Ok(format!("{}{key}", self.prefix()))
        } else {
            Err(ApiError::internal("not a storage key"))
        }
    }
}

#[async_trait]
impl Storage for S3 {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.write(key, bytes).await
    }

    async fn put_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        self.write_new(key, bytes).await
    }

    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        let (name, whole) = (self.object(key)?, Most::Whole(most));
        let answer = self.call("GET", &name, &[], (vec![], None), whole).await?;
        if answer.status.is_success() && length(&answer.headers).is_none() {
            tracing::warn!(most, "the file store gave no length with an object, which is read up to the most it may have");
        }
        match answer.status.as_u16() {
            404 => Ok(None),
            200 => answer.body.map(Some).map_err(|_| failed("get", None)),
            _ => Err(failed("get", Some(answer.status.as_u16()))),
        }
    }

    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        let (name, none) = (self.object(key)?, Most::Bytes(0));
        let answer = self.call("HEAD", &name, &[], (vec![], None), none).await?;
        match answer.status.as_u16() {
            404 => Ok(None),
            200 => length(&answer.headers)
                .map(Some)
                .ok_or_else(|| failed("size without a length", None)),
            _ => Err(failed("size", Some(answer.status.as_u16()))),
        }
    }

    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        if len == 0 {
            return Ok(self.size(key).await?.map(|_| vec![]));
        }
        let last = start.saturating_add(len - 1);
        let range = Some(("range", format!("bytes={start}-{last}")));
        let most = Most::Part {
            start,
            len,
            whole: self.most_whole,
        };
        let answer = self
            .call("GET", &self.object(key)?, &[], (vec![], range), most)
            .await?;
        let body = |answer: Response| answer.body.map_err(|_| failed("read a part", None));
        match answer.status.as_u16() {
            404 => Ok(None),
            // Past the end of the bytes.
            416 => Ok(Some(vec![])),
            // Other bytes than the ones asked for would stand in the middle of a file, and nobody would see it.
            206 if part_start(&answer.headers) != Some(start) => {
                Err(failed("read another part than asked for", Some(206)))
            }
            200 if answer.headers.contains_key("content-range") => Err(failed(
                "read a part that is called the whole object",
                Some(200),
            )),
            // A store that ignores `Range` answers 200 with the whole object, and only the part was kept of it.
            200 | 206 => body(answer).map(Some),
            _ => Err(failed("read a part", Some(answer.status.as_u16()))),
        }
    }

    async fn forget(&self, key: &str) -> ApiResult<()> {
        let name = self.object(key)?;
        // Every key of the list starts with the name of a copy of this file, or the list is an error (issue #1838). The list is whole before
        // anything is deleted, and the original goes last: while a copy is left, the original is too, and forgetting the key again finds
        // both (issue #1235).
        self.delete_copies(&name).await?;
        self.delete(&name).await?;
        // A resize that was at work when the copies were listed may have kept one since (issue #1839).
        self.delete_copies(&name).await
    }

    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        let mut kept = vec![];
        self.each_key(&mut |key| kept.push(key)).await?;
        Ok(kept)
    }

    async fn each_key(&self, each: &mut (dyn FnMut(Kept) + Send)) -> ApiResult<()> {
        let now = now_secs() as i64;
        let mut hand_over = |(name, when): Object| {
            let key = name.strip_prefix(self.prefix()).filter(|k| valid_key(k));
            if let Some(key) = key.map(str::to_string) {
                let age = Duration::from_secs(when.map_or(0, |w| (now - w).max(0) as u64));
                each(Kept { key, age });
            }
        };
        self.walk(self.prefix(), MOST_PAGES, &mut hand_over).await
    }

    async fn copies(&self, key: &str) -> ApiResult<usize> {
        Ok(self.copies_of(&self.object(key)?).await?.len())
    }
}

#[cfg(test)]
#[path = "s3_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "s3_wrong_answers_tests.rs"]
mod wrong_answers_tests;

#[cfg(test)]
#[path = "s3_address_tests.rs"]
mod address_tests;
