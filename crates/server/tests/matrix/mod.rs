//! The matrix of issue #1375: every line of `access_matrix.table` is sent as every caller ([`callers`]) and its status is compared with
//! the line. What a request names is made for that one request: content, model, roles and people in [`things`], and the account the
//! routes under `/auth` and `/users/me` are about in [`account`], so no request meets what another one changed.

pub mod account;
pub mod callers;
pub mod table;
pub mod things;

use crate::common::providers::{enable, rig_on, Rig};
use crate::common::uploads::{picture, upload_parts, with_memory_store};
use crate::common::{documented, send, send_with, Services};
use callers::{Account, Caller, NAMES};
use headla_testkit::http::{answer, conform, request};
use headla_testkit::Env;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use table::Line;
use tower::ServiceExt;

/// The password of every account the matrix makes.
pub const PASSWORD: &str = "fixture-key-delta-8817-unused";

/// What the requests of a run share: the environment, the administrator who makes things, and a sign-in provider on this machine.
pub struct Kit<'a> {
    pub env: &'a Env,
    pub s: Services,
    pub admin: String,
    pub rig: Rig,
}

impl<'a> Kit<'a> {
    pub async fn new(env: &'a Env) -> Kit<'a> {
        let rig = rig_on(with_memory_store(env).0).await;
        let google = enable(&rig, "google", json!({})).await;
        assert_eq!(google.status, 200, "{}", google.body);
        let (s, admin) = (rig.s.clone(), rig.admin.clone());
        Kit { env, s, admin, rig }
    }

    /// New services on the same database: their count of attempts starts again, so no request is refused for the ones before it. The
    /// limits have tests of their own.
    fn forget_attempts(&mut self) {
        self.s = with_memory_store(self.env).0;
        self.rig.s = self.s.clone();
    }

    /// The `data` of what `POST uri` makes, as the administrator.
    pub async fn answer(&self, uri: &str, body: Value) -> Value {
        let a = send(&self.s, "POST", uri, Some(&self.admin), body).await;
        assert!(a.status < 300, "POST {uri}: {} {}", a.status, a.body);
        a.body["data"].clone()
    }

    /// The same, its id.
    pub async fn made(&self, uri: &str, body: Value) -> String {
        text(&self.answer(uri, body).await["id"])
    }

    /// A new person with the password [`PASSWORD`] and this role; their id.
    pub async fn person(&self, email: &str, role: Option<&str>) -> String {
        let roles: Vec<&str> = role.into_iter().collect();
        let body = json!({"email": email, "password": PASSWORD, "roles": roles});
        self.made("/users", body).await
    }

    /// Run `sql` with two values, for what no request can make. It has to change one row.
    pub async fn run(&self, sql: &'static str, first: &str, second: &str) {
        let done = sqlx::query(sql).bind(first).bind(second);
        let done = done.execute(&self.env.db.pool).await.unwrap();
        assert_eq!(done.rows_affected(), 1, "{sql}");
    }

    /// The one text `sql` finds for `value`.
    pub async fn read(&self, sql: &'static str, value: &str) -> String {
        let found = sqlx::query_scalar(sql).bind(value);
        found.fetch_one(&self.env.db.pool).await.unwrap()
    }
}

/// An id as text, whether the API gave a text or a number.
pub fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

/// One request: what was made for it, by name, and the account it is about.
pub struct Cell<'a> {
    pub kit: &'a Kit<'a>,
    /// A number no other request has.
    pub n: usize,
    pub me: Account,
    pub made: BTreeMap<String, String>,
    /// The cookie of the browser, for the return of a sign-in provider.
    pub cookie: String,
}

impl Cell<'_> {
    /// `text` with each `<name>` replaced by what it names, made now unless this request has it already.
    async fn filled(&mut self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, (name, after))) = rest
            .split_once('<')
            .and_then(|(before, tail)| Some((before, tail.split_once('>')?)))
        {
            if !self.made.contains_key(name) {
                let value = self.make(name).await;
                self.made.insert(name.into(), value);
            }
            out.push_str(before);
            out.push_str(&self.made[name]);
            rest = after;
        }
        out + rest
    }

    async fn make(&mut self, name: &str) -> String {
        if let Some(value) = account::make(self, name).await {
            return value;
        }
        let value = things::make(self, name).await;
        value.unwrap_or_else(|| panic!("the table names <{name}>, which nothing makes"))
    }
}

/// Is `uri` about the caller's own account, or about signing in?
fn own_account(uri: &str) -> bool {
    uri.starts_with("/auth/") || uri.starts_with("/users/me")
}

/// What `line` answers `caller`: the status, and the problem document when it is one.
async fn ask(
    kit: &Kit<'_>,
    (line, n): (&Line, usize),
    caller: &Caller,
    app: Option<&axum::Router>,
) -> (u16, Value) {
    let mut cell = Cell {
        kit,
        n,
        me: Account::default(),
        made: BTreeMap::new(),
        cookie: String::new(),
    };
    cell.me.password = caller.password.clone();
    let own = own_account(&line.uri);
    if own {
        let email = format!("own-{n}@example.com");
        kit.person(&email, caller.role.as_deref()).await;
        cell.me = callers::signed(kit, &email, PASSWORD).await;
    }
    let uri = cell.filled(&line.uri).await;
    let body = cell.filled(&line.body).await;
    // After what was made: turning two-factor sign-in on gives the account a new session.
    let bearer = match own && caller.role.is_some() {
        true => Some(cell.me.access.clone()),
        false => caller.credential.clone(),
    };
    let (method, path) = line.route.split_once(' ').unwrap_or_default();
    if let Some(app) = app {
        let asked = request(method, &uri, bearer.as_deref(), &body);
        let (status, _, body) = answer(app.clone().oneshot(asked).await.unwrap()).await;
        return (status, body);
    }
    let doc = documented::DOC.doc();
    assert_eq!(conform::route(doc, method, &uri), Some(path), "{uri}");
    if body == "@upload" {
        let parts = [("file", Some("matrix.png"), &picture()[..])];
        let sent = upload_parts(&kit.s, bearer.as_deref(), &parts).await;
        return (sent.status, sent.json());
    }
    let sent = match body.as_str() {
        "" => Value::Null,
        text => {
            serde_json::from_str(text).unwrap_or_else(|e| panic!("{}: {e}: {text}", line.route))
        }
    };
    let headers = [("cookie", cell.cookie.as_str())];
    let headers = &headers[..usize::from(!cell.cookie.is_empty())];
    let a = send_with(&kit.s, method, &uri, bearer.as_deref(), sent, headers).await;
    // The return of a provider is 303 for a failed sign-in too; the address says which it is.
    let to = a.first("location");
    assert!(!to.contains("sign_in_error"), "{}: {to}", line.route);
    (a.status, a.body)
}

/// Send every line as each caller of `names`, to `app` when given (a test that plants a route), else to Headla. Every cell where the
/// answer is not the one of the table.
pub async fn differences(
    env: &Env,
    lines: &[Line],
    names: &[&str],
    app: Option<&axum::Router>,
) -> Vec<String> {
    let mut kit = Kit::new(env).await;
    let people = callers::all(&kit).await;
    let mut out = vec![];
    for (row, line) in lines.iter().enumerate() {
        for (column, (caller, expected)) in people.iter().zip(&line.expected).enumerate() {
            if !names.contains(&caller.name) {
                continue;
            }
            let n = row * NAMES.len() + column;
            kit.forget_attempts();
            let (status, body) = ask(&kit, (line, n), caller, app).await;
            if status != *expected {
                let (route, name) = (&line.route, caller.name);
                out.push(format!(
                    "{route} as {name}: the table says {expected}, the server answered {status} {} {}",
                    body["detail"], body["errors"]
                ));
            }
        }
    }
    out
}
