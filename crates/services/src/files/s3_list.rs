//! Reading one page of the S3 listing (`ListObjectsV2`): the key and the time of each object and the token of the next page. The answer
//! is a small, fixed XML document, so it is read by its elements, with the five entities XML has, and no XML crate is added.
//! [`S3::walk`] follows the pages to the last one, up to a limit.

use super::s3::{failed, MOST_PAGE, S3};
use headla_core::ApiResult;
use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};

/// The keys a page of the S3 API holds at most.
const PAGE_KEYS: usize = 1000;
/// The most bytes of names and page tokens that a listing has for each page it may have. A page of names that Headla writes stays below
/// it, unless its prefix is far longer than usual.
const PAGE_TEXT: usize = 256 * 1024;
/// The most pages of the copies of one file. A picture keeps at most 50 copies for each server (`super::copies`), so one page is
/// enough for any real store; the rest is room for a store with small pages.
pub(super) const MOST_COPY_PAGES: usize = 10;
/// The most pages of all keys, which the nightly sweep lists.
pub(super) const MOST_PAGES: usize = 2000;

/// An object's key and when it was last written (seconds since 1970, when the store said).
pub(super) type Object = (String, Option<i64>);

/// One page of the listing.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Page {
    pub objects: Vec<Object>,
    /// The token of the next page, when there is one.
    pub next: Option<String>,
}

/// The texts of every `<tag>…</tag>` in `xml`, in order (an opening tag may carry attributes, as `xmlns` on the root).
fn elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut found = vec![];
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        let Some(end_of_tag) = after.find('>') else {
            break;
        };
        let attributes = &after[..end_of_tag];
        let inner = &after[end_of_tag + 1..];
        if !(attributes.is_empty() || attributes.starts_with(char::is_whitespace)) {
            rest = inner;
            continue;
        }
        let Some(end) = inner.find(&close) else { break };
        found.push(&inner[..end]);
        rest = &inner[end + close.len()..];
    }
    found
}

/// The text of an XML element with its entities read.
fn text(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The page in `xml`; None when it is not a listing (or says there is more without saying where).
pub(super) fn page(xml: &str) -> Option<Page> {
    let result = elements(xml, "ListBucketResult").into_iter().next()?;
    // An object without a name is no listing either: a copy would stay in the store and nobody would hear of it.
    let objects = elements(result, "Contents")
        .into_iter()
        .map(|object| {
            let key = text(elements(object, "Key").first()?);
            let when = elements(object, "LastModified")
                .first()
                .and_then(|t| headla_core::time::stamp::epoch(&text(t)));
            Some((key, when))
        })
        .collect::<Option<Vec<_>>>()?;
    // One that is empty or not closed is not among the elements.
    if objects.len() != result.matches("<Contents").count() {
        return None;
    }
    let truncated = elements(result, "IsTruncated").first() == Some(&"true");
    let next = elements(result, "NextContinuationToken")
        .first()
        .map(|t| text(t));
    if truncated && next.is_none() {
        return None;
    }
    Some(Page {
        objects,
        next: next.filter(|_| truncated),
    })
}

impl S3 {
    /// Every key that starts with `prefix`, with when it was written, over every page of the listing (see [`walk`](S3::walk)).
    pub(super) async fn list(&self, prefix: &str, most_pages: usize) -> ApiResult<Vec<Object>> {
        let mut found = vec![];
        self.walk(prefix, most_pages, &mut |object| found.push(object))
            .await?;
        Ok(found)
    }

    /// Hand each object whose key starts with `prefix` to `each`, a page at a time, so only one page is in memory. A store that names any
    /// other key did not do what was asked, so nothing it names is trusted: the listing is an error (issue #1838). So is one of more than
    /// `most_pages` pages, or of more keys ([`PAGE_KEYS`]) or text ([`PAGE_TEXT`]) than that many pages hold: whatever the store answers,
    /// the listing ends, and what a caller keeps of it has a limit (issue #1848). An error may come after some objects.
    pub(super) async fn walk(
        &self,
        prefix: &str,
        most_pages: usize,
        each: &mut (dyn FnMut(Object) + Send),
    ) -> ApiResult<()> {
        // A token may be long, so what is kept of each is a hash.
        let (hashes, mut seen) = (RandomState::new(), HashSet::new());
        let mut token: Option<String> = None;
        let (mut keys, mut text) = (0, 0);
        for _ in 0..most_pages {
            let listed = self.page_at(prefix, token).await?;
            text += listed.next.as_ref().map_or(0, String::len);
            text += listed.objects.iter().map(|(k, _)| k.len()).sum::<usize>();
            if text > most_pages * PAGE_TEXT {
                return Err(failed("list more text than the limit", None));
            }
            keys += listed.objects.len();
            if keys > most_pages * PAGE_KEYS {
                return Err(failed("list more keys than the limit", None));
            }
            listed.objects.into_iter().for_each(&mut *each);
            let Some(next) = listed.next else {
                return Ok(());
            };
            // A store whose pages go round is told at once, not at the limit.
            if !seen.insert(hashes.hash_one(&next)) {
                return Err(failed("list past a page that came before", None));
            }
            token = Some(next);
        }
        Err(failed("list more pages than the limit", None))
    }

    /// The page of the keys that start with `prefix` at `token` (None: the first one).
    async fn page_at(&self, prefix: &str, token: Option<String>) -> ApiResult<Page> {
        let mut query = vec![
            ("list-type".to_string(), "2".to_string()),
            ("prefix".to_string(), prefix.to_string()),
        ];
        query.extend(token.map(|t| ("continuation-token".to_string(), t)));
        let answer = self
            .call("GET", "", &query, (vec![], None), MOST_PAGE)
            .await?;
        if !answer.status.is_success() {
            return Err(failed("list", Some(answer.status.as_u16())));
        }
        let xml = answer.body.map_err(|_| failed("list", None))?;
        let listed =
            page(&String::from_utf8_lossy(&xml)).ok_or_else(|| failed("read the list", None))?;
        if !listed
            .objects
            .iter()
            .all(|(key, _)| key.starts_with(prefix))
        {
            return Err(failed("list a key outside the prefix", None));
        }
        Ok(listed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_gives_its_keys_their_times_and_the_next_token() {
        let xml = "<?xml version=\"1.0\"?><ListBucketResult xmlns=\"x\"><Name>b</Name><IsTruncated>true</IsTruncated>\
            <NextContinuationToken>1a&amp;b=</NextContinuationToken><Contents><Key>k.w10</Key><LastModified>2013-05-24T00:00:01.000Z</LastModified>\
            </Contents><Contents><Key>k2</Key></Contents></ListBucketResult>";
        let wanted = Page {
            objects: vec![("k.w10".into(), Some(1_369_353_601)), ("k2".into(), None)],
            next: Some("1a&b=".into()),
        };
        assert_eq!(page(xml), Some(wanted));
        let last = "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>";
        assert_eq!(page(last), Some(Page::default()));
        assert_eq!(page("<Error><Code>AccessDenied</Code></Error>"), None);
        assert_eq!(
            page("<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>"),
            None,
            "more pages without a token would never end"
        );
        for wrong in [
            "<Contents><Size>1</Size></Contents>",
            "<Contents/>",
            "<Contents><Key>b</Key>",
        ] {
            let xml = format!(
                "<ListBucketResult><Contents><Key>a</Key></Contents>{wrong}</ListBucketResult>"
            );
            assert_eq!(page(&xml), None, "an object without a name: {wrong}");
        }
    }
}
