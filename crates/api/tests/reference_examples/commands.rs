//! The commands of the reference pages: read from the pages, put in an order in which each finds what it needs, and sent to things
//! that exist instead of the ids the examples make up.

use super::repository;
use std::collections::BTreeMap;
use std::fs;

/// The text between the single quotes after `flag` in a command, as the shell reads it.
fn quoted(command: &str, flag: &str) -> Vec<String> {
    let start = format!("{flag} '");
    let parts = command.split(start.as_str()).skip(1);
    parts
        .map(|p| p.replace(r"'\''", "\u{1}"))
        .map(|p| {
            p.split('\'')
                .next()
                .unwrap_or_default()
                .replace('\u{1}', "'")
        })
        .collect()
}

/// What a command sends.
pub enum Body {
    /// This JSON, or nothing.
    Text(String),
    /// A file with the `data` of the answer to `GET` of this path, as the note of the example says.
    DataOf(String),
    /// A form of these fields, each `name=value` or `name=@file`.
    Form(Vec<String>),
}

/// A command of the pages.
pub struct Command {
    pub method: String,
    /// The path and the query.
    pub uri: String,
    pub body: Body,
}

/// The body of `command`; `note` is the text of the page before it.
fn body(command: &str, note: &str) -> Body {
    if command.contains("-F ") {
        return Body::Form(quoted(command, "-F"));
    }
    if let Some(file) = command.split("-d @").nth(1) {
        let says = format!("`{}` holds the `data` of `GET ", file.trim());
        let source = note.rsplit(says.as_str()).next().unwrap();
        assert!(source.len() < note.len(), "no note says what {file} holds");
        return Body::DataOf(source.split('`').next().unwrap().to_string());
    }
    Body::Text(quoted(command, "-d").pop().unwrap_or_default())
}

/// Every command of the pages.
pub fn commands() -> Vec<Command> {
    let folder = repository().join("docs/reference");
    let pages = fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
    let mut out = vec![];
    for page in pages.filter(|p| p.to_string_lossy().contains("/api-")) {
        let text = fs::read_to_string(page).unwrap();
        let blocks: Vec<&str> = text.split("```sh\n").collect();
        for pair in blocks.windows(2) {
            let command = pair[1].split("\n```").next().unwrap();
            let note = pair[0].rsplit("**Example**").next().unwrap();
            let method = command
                .split("-X ")
                .nth(1)
                .map_or("GET", |m| m.split(' ').next().unwrap());
            let path = command.split("https://cms.example.com").nth(1).unwrap();
            let path = path.split_whitespace().next().unwrap();
            let query: Vec<String> = quoted(command, "--data-urlencode")
                .iter()
                .map(|q| encoded(q))
                .collect();
            let uri = if query.is_empty() {
                path.to_string()
            } else {
                format!("{path}?{}", query.join("&"))
            };
            out.push(Command {
                method: method.to_string(),
                uri,
                body: body(command, note),
            });
        }
    }
    out
}

/// `text` as the value of a query string.
pub fn encoded(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~=&*,".contains(&b);
    text.bytes()
        .map(|b| match b {
            b if plain(b) => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// The ids the examples make up.
const MADE_UP: [&str; 2] = ["0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77", "42"];

/// The commands the demo project refuses for the state it is in, and not for what they say (`{id}` is a made-up one): it is set up,
/// its authors have several articles each, its administrator has a password and no second factor, nothing made a job, the new
/// person is active and never signed in, and the drafts of the article and of the file are live by then. Every other command has to succeed.
pub const REFUSED: [(&str, u16); 16] = [
    ("DELETE /files/{id}/draft", 404),
    ("DELETE /items/articles/{id}/draft", 404),
    ("POST /setup", 409),
    ("POST /relations/convert", 409),
    ("POST /auth/2fa/codes", 409),
    ("POST /auth/2fa/disable", 409),
    ("POST /auth/2fa/enable", 409),
    ("POST /auth/identities/fresh", 403),
    ("POST /auth/password/add", 409),
    ("POST /auth/the-method/callback", 404),
    ("POST /auth/the-method/enrol", 404),
    ("GET /jobs/{id}", 404),
    ("POST /jobs/{id}/cancel", 404),
    ("POST /jobs/{id}/retry", 404),
    ("POST /users/{id}/invite", 409),
    ("DELETE /users/{id}/sessions/{id}", 404),
];

/// `METHOD /path` with `{id}` for each id the example made up, as [`REFUSED`] writes it.
pub fn written(method: &str, uri: &str) -> String {
    let command = format!("{method} {uri}");
    MADE_UP.iter().fold(command, |c, id| c.replace(id, "{id}"))
}

/// When a command is sent. An order names every collection or field, so it comes before one is added; then what makes things, the
/// lists before what lies in them; then what reads, changes or attaches them, and what needs a changed item. An index is named after its
/// fields, so it goes before a rename. What deletes comes last, and a collection goes after everything it holds.
pub fn turn(Command { method, uri, .. }: &Command) -> (u8, isize, String) {
    let depth = uri.matches('/').count() as isize;
    let (phase, depth) = match method.as_str() {
        "PUT" if uri.contains("/access-policies/") => (2, depth),
        "PUT" => (0, depth),
        "DELETE" if uri.starts_with("/indexes") => (4, depth),
        _ if uri.ends_with("/publish") || uri.contains("/revisions/") => (3, depth),
        _ if uri.ends_with("/rename") => (5, depth),
        "POST" => (1, depth),
        "DELETE" if uri.starts_with("/collections") => (7, depth),
        "DELETE" => (6, -depth),
        _ => (2, depth),
    };
    (phase, depth, format!("{method} {uri}"))
}

/// `uri` with the id of a thing that exists for each id the example made up; `made` has one by the path of its list. The policies of a
/// role are attached from the list `/access-policies`, so their ids come from there.
pub fn existing(uri: &str, made: &BTreeMap<String, String>) -> String {
    let (path, query) = uri.split_at(uri.find('?').unwrap_or(uri.len()));
    let mut real = String::new();
    for part in path.split('/').skip(1) {
        let list = match real.ends_with("/access-policies") {
            true => "/access-policies",
            false => real.as_str(),
        };
        let known = made.get(list).filter(|_| MADE_UP.contains(&part));
        let part = known.map_or(part, String::as_str);
        real = format!("{real}/{part}");
    }
    real + query
}
