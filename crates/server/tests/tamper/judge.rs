//! What the answers to a tampered request say (issue #1376), without a server: whether another person's object is told apart from a missing
//! one, and whether the caller's own object was reached. `tests/object_ids.rs` holds these rules to planted faults.

use serde_json::Value;

/// What is wrong with the answers to a tampered request.
#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    /// What a line of the table can name ([`is_a_kind`]).
    pub kind: String,
    /// The answers, for a person who reads the failed test.
    pub said: String,
}

impl Fault {
    fn new(kind: &str, said: String) -> Fault {
        let kind = kind.to_string();
        Fault { kind, said }
    }

    /// A refused request changed `table`, or the bytes of the stored files.
    pub fn changed(table: &str) -> Fault {
        let said = format!("a tampered request changed {table}");
        Fault::new(&format!("changed {table}"), said)
    }
}

/// Is `kind` one that a [`Fault`] can have?
pub fn is_a_kind(kind: &str) -> bool {
    let changed = kind.strip_prefix("changed ");
    let named = |table: &str| !table.is_empty() && !table.contains(',');
    matches!(kind, "told apart" | "let in" | "quotes the database") || changed.is_some_and(named)
}

/// What `found` has beside the kinds a line expects, and the expected ones that are gone: a known fault hides no other.
pub fn unexpected(found: &[Fault], expected: &[String]) -> Vec<String> {
    let other = found.iter().filter(|f| !expected.contains(&f.kind));
    let gone = (expected.iter()).filter(|kind| !found.iter().any(|f| f.kind == **kind));
    let gone = gone.map(|kind| format!("no longer {kind}, so take that out of the line"));
    other.map(|f| f.said.clone()).chain(gone).collect()
}

/// What a caller sees of an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub status: u16,
    /// The headers that say something about the object, and the body; each value asked for is written as its `<name>`.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// Headers that differ between any two answers: the id and the length of the answer, and what is left of the caller's rate limit.
fn differs_anyway(name: &str) -> bool {
    matches!(name, "x-request-id" | "content-length" | "date") || name.starts_with("ratelimit")
}

/// `text` with each value of `asked` (name, value) written as `<name>` where it stands as a word of its own, so two answers that differ only
/// in the ID that was asked for are equal.
pub fn without_ids(text: &str, asked: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut before = ' ';
    let in_word = |c: char| c.is_alphanumeric() || c == '_';
    while let Some(c) = rest.chars().next() {
        let found = asked.iter().find(|(_, value)| {
            let after = rest.strip_prefix(value.as_str());
            !in_word(before) && after.is_some_and(|a| !a.chars().next().is_some_and(in_word))
        });
        let taken = match found {
            Some((name, value)) if !value.is_empty() => {
                out.push_str(&format!("<{name}>"));
                value.len()
            }
            _ => {
                out.push(c);
                c.len_utf8()
            }
        };
        before = rest[..taken].chars().next_back().unwrap_or(' ');
        rest = &rest[taken..];
    }
    out
}

/// The answer as [`Seen`]; `asked` are the values the request named.
pub fn seen(
    (status, headers, body): (u16, &[(String, String)], &[u8]),
    asked: &[(String, String)],
) -> Seen {
    let kept = headers.iter().filter(|(name, _)| !differs_anyway(name));
    Seen {
        status,
        headers: kept
            .map(|(name, value)| (name.clone(), without_ids(value, asked)))
            .collect(),
        body: without_ids(&String::from_utf8_lossy(body), asked),
    }
}

/// `body`, the answer of a request that saved something, without what is new in every answer: the ID and the times of what was saved, and the
/// version of a draft, which counts the saves of every draft, with the one before it (of the caller's own draft, which the second request saves again).
pub fn without_what_is_new(body: &[u8]) -> Vec<u8> {
    let Ok(mut said) = serde_json::from_slice::<Value>(body) else {
        return body.to_vec();
    };
    for name in [
        "id",
        "created_at",
        "updated_at",
        "version",
        "previous_version",
    ] {
        if let Some(value) = said.pointer_mut(&format!("/data/{name}")) {
            *value = "new".into();
        }
    }
    said.to_string().into_bytes()
}

impl Seen {
    /// The answer in short: the headers `other` does not have the same, and the body.
    fn beside(&self, other: &Seen) -> String {
        let headers = self.headers.iter().filter(|h| !other.headers.contains(h));
        let headers: Vec<_> = headers.collect();
        format!("{} {headers:?} {}", self.status, self.body)
    }
}

/// What gives another person's object away: an answer that is not the one of a missing object.
pub fn told_apart(other: &Seen, missing: &Seen) -> Option<Fault> {
    (other != missing).then(|| {
        let (other, missing) = (other.beside(missing), missing.beside(other));
        let said = format!("another person's object answered {other}, a missing one {missing}");
        Fault::new("told apart", said)
    })
}

/// What the database says of its constraints never reaches an answer (issue #1445).
pub fn quotes_the_database(seen: &Seen) -> Option<Fault> {
    let quoted = seen.body.to_lowercase().contains("constraint");
    let said = || format!("the answer quotes the database: {}", seen.body);
    quoted.then(|| Fault::new("quotes the database", said()))
}

/// A caller who holds no right to the object is refused for every ID alike.
pub fn not_refused_alike(existing: &Seen, missing: &Seen) -> Option<Fault> {
    if existing.status < 400 {
        let got = existing.beside(missing);
        let said = format!("a caller without the right got {got}");
        return Some(Fault::new("let in", said));
    }
    told_apart(existing, missing)
}

/// The positive control: the request works for the object the caller may reach, and a read answers that object, which holds one of `marks`.
pub fn not_reached(method: &str, (status, body): (u16, &[u8]), marks: &[String]) -> Option<String> {
    if !(200..300).contains(&status) {
        let said = serde_json::from_slice::<Value>(body).unwrap_or_default();
        let (detail, errors) = (&said["detail"], &said["errors"]);
        return Some(format!(
            "the positive control failed: {status} {detail} {errors}"
        ));
    }
    let holds = |mark: &String| {
        let mut parts = body.windows(mark.len().max(1));
        parts.any(|part| part == mark.as_bytes())
    };
    (method == "GET" && !marks.iter().any(holds)).then(|| {
        let said = String::from_utf8_lossy(body);
        format!("the positive control failed: none of {marks:?} is in {said}")
    })
}
