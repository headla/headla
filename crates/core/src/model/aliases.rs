//! Old keys that still work (issue #2): when a collection or a field is renamed, the old key can keep working in requests for a
//! period the person chose. A request that names the old key is read as if it named the new one, and the answer carries
//! `Deprecation` (and `Sunset`, the end of the period) so a client finds out. The answer itself uses the new key.

use super::Snapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;

mod body;
mod sight;
mod walk;
use body::written_now;
use sight::{needs, Sight};
pub use sight::{May, Use};
use walk::{field_now, query_now};

/// What an alias stands for.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AliasKind {
    Collection,
    Field,
}

/// An old key that still works until `expires` (seconds since 1970).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct KeyAlias {
    pub kind: AliasKind,
    /// For a field: the collection it belongs to (by its current key); empty for a collection.
    #[serde(default)]
    pub collection: String,
    pub old_key: String,
    pub new_key: String,
    pub expires: i64,
    /// When the alias was made, the moment of the rename (seconds since 1970): what `Deprecation` says.
    #[serde(default)]
    pub created: i64,
}

impl KeyAlias {
    /// Does it still work at `now`?
    pub fn active(&self, now: i64) -> bool {
        self.expires > now
    }
}

impl Snapshot {
    /// The alias that makes `old` mean a collection, while it works.
    pub fn collection_alias(&self, old: &str, now: i64) -> Option<&KeyAlias> {
        self.aliases
            .iter()
            .find(|a| a.kind == AliasKind::Collection && a.old_key == old && a.active(now))
    }

    /// The alias that makes `old` mean a field of `collection` (its current key), while it works.
    pub fn field_alias(&self, collection: &str, old: &str, now: i64) -> Option<&KeyAlias> {
        self.aliases.iter().find(|a| {
            a.kind == AliasKind::Field
                && a.collection == collection
                && a.old_key == old
                && a.active(now)
        })
    }
}

/// A request as the aliases read it: the method, the path, the decoded query pairs and the JSON body, the last two when there are any. A
/// `PATCH` that makes the one item of a single-item collection is given as the `POST` it amounts to (issue #1460).
pub type Parts<'a> = (
    &'a str,
    &'a str,
    Option<&'a [(String, String)]>,
    Option<&'a Value>,
);

/// What reading a request through the aliases found: the request as it is now, and the aliases it used.
#[derive(Debug, Default, PartialEq)]
pub struct Translated {
    pub path: String,
    /// The query as (name, value) pairs, decoded.
    pub query: Option<Vec<(String, String)>>,
    pub body: Option<Value>,
    /// The aliases the request named: they decide the headers of the answer.
    pub used: Vec<KeyAlias>,
}

/// A request read for one caller: what it is now, and what it named that the caller may not use.
#[derive(Debug, Default, PartialEq)]
pub struct Reading {
    /// None when the request names no alias the caller may use: it is left as it is.
    pub now: Option<Translated>,
    /// The old keys of fields that stayed as they were sent in some part of the request, because the caller may not make that use of the
    /// field. Another part may have used the same alias.
    pub refused: Vec<KeyAlias>,
}

/// The collection a path of the items, collections or fields routes names, and where it stands in the path.
fn collection_in(path: &str) -> Option<(usize, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["", "items" | "collections" | "fields", name, ..] if !name.is_empty() => {
            Some((2, (*name).to_string()))
        }
        _ => None,
    }
}

/// The request as [`read`] finds it, when it names an alias the caller may use.
pub fn translate(snap: &Snapshot, parts: Parts<'_>, now: i64, may: May<'_>) -> Option<Translated> {
    read(snap, parts, now, may).now
}

/// Read a request through the aliases of the snapshot: the collection in the path, and the keys of the query and the body, each
/// read in the collection it belongs to (relations are followed). An old key whose collection or field the caller may not use (`may`) stays
/// as it was sent, so the answer is that of a key that does not exist (issue #1429).
pub fn read(snap: &Snapshot, parts: Parts<'_>, now: i64, may: May<'_>) -> Reading {
    if snap.aliases.is_empty() {
        return Reading::default();
    }
    let refused = RefCell::new(vec![]);
    let now = read_noting(snap, parts, now, may, &refused);
    let refused = refused.into_inner();
    Reading { now, refused }
}

fn read_noting(
    snap: &Snapshot,
    (method, path, query, body): Parts<'_>,
    now: i64,
    may: May<'_>,
    refused: &RefCell<Vec<KeyAlias>>,
) -> Option<Translated> {
    let (at, named) = collection_in(path)?;
    let sent: Vec<&str> = path.split('/').collect();
    let mut parts: Vec<String> = sent.iter().map(|part| (*part).to_string()).collect();
    let items = parts[1] == "items";
    let makes = if items {
        Use::Read
    } else {
        Use::Model(needs(method, &sent))
    };
    let sight = Sight {
        snap,
        may,
        makes,
        refused,
    };
    let mut used = vec![];
    let collection = match sight.collection_alias(&named, now) {
        Some(a) => {
            used.push(a.clone());
            a.new_key.clone()
        }
        None => named.clone(),
    };
    parts[at] = collection.clone();
    // `/fields/posts/old`: the field in the path.
    if parts.len() > 3 && parts[1] == "fields" {
        parts[3] = field_now(&sight, &collection, &parts[3], now, &mut used);
    }
    let new_query = query.map(|q| query_now(&sight, &collection, q, now, &mut used));
    let route = (method, sent.as_slice());
    let new_body = body.map(|b| body_now(&sight, route, (items, &collection), b, now, &mut used));
    if used.is_empty() {
        return None;
    }
    Some(Translated {
        path: parts.join("/"),
        query: new_query,
        body: new_body,
        used,
    })
}

/// The body of a request as it is now: an items body is read as a write in the collection, a model body stays as it was sent.
fn body_now(
    sight: &Sight<'_>,
    route: (&str, &[&str]),
    (items, collection): (bool, &str),
    body: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    if !items {
        return body.clone();
    }
    let makes = Use::Write(needs(route.0, route.1));
    let sight = Sight { makes, ..*sight };
    written_now(&sight, route, collection, body, now, used)
}

/// The earliest end of the periods of the aliases a request used: what `Sunset` says.
pub fn sunset(used: &[KeyAlias]) -> Option<i64> {
    used.iter().map(|a| a.expires).min()
}

/// The earliest moment the aliases a request used were made: what `Deprecation` says (RFC 9745).
pub fn deprecated_since(used: &[KeyAlias]) -> Option<i64> {
    used.iter().map(|a| a.created).min()
}

/// A moment (seconds since 1970) as an HTTP date, the form `Sunset` uses: `Sun, 06 Nov 1994 08:49:37 GMT`.
pub fn http_date(secs: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let date = crate::time::Date::from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400);
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        DAYS[date.weekday() as usize],
        date.d,
        MONTHS[date.m as usize - 1],
        date.y,
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
#[path = "aliases_tests.rs"]
mod tests;
