//! The answers of reads against PostgreSQL equal a copy recorded before the deep read moved from the database crate to the
//! item service (`deep_read_answers.golden.txt`, issue #198): for four callers (the system, an editor, an author, anyone),
//! lists and single reads of the demo collections with and without nested fields, aggregates, filters, paging, a single-item
//! collection, a collection the caller may not read and a missing item. The text is what the API sends, so a change here
//! is a change for clients. To record the file again after a deliberate change run
//! `cargo test -p headla-services --test deep_read_answers -- --ignored bless`.

use headla_core::{Caller, Key, Query};
use headla_testkit::{with_env, Env, AUTHOR_PW, EDITOR_PW};
use serde_json::Value;
use std::path::PathBuf;

fn query(text: &str) -> Query {
    let pairs: Vec<(String, String)> = text
        .split('&')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Query::parse(&pairs).unwrap_or_default()
}

/// Lists, as `collection?query`.
const LISTS: [&str; 20] = [
    "articles?sort=id",
    "articles?sort=id&fields=title",
    "articles?sort=id&fields=title,author.name",
    "articles?sort=id&fields=title,author.name,author.id",
    "articles?sort=id&fields=*,author.*",
    "articles?sort=id&fields=author.*",
    "articles?sort=id&fields=id,author",
    "articles?sort=-views&limit=2&fields=title,views&count=*",
    "articles?sort=id&page=2&limit=2&fields=id,title&count=all,matching",
    "articles?aggregate[count]=*",
    "articles?aggregate[sum]=views&aggregate[count]=*",
    "articles?search=roadmap&fields=id,title",
    "articles?filter[author][name][_eq]=Mara Lindqvist&fields=id,title",
    "authors?sort=id&fields=id,name",
    "authors?sort=id&fields=*",
    "authors?aggregate[count]=*",
    "site_settings?fields=*",
    "site_settings",
    "headla_users?fields=*",
    "ghosts",
];

/// Single reads, as `collection/id?query`.
const ITEMS: [&str; 7] = [
    "articles/1?fields=*",
    "articles/1?fields=title,author.name",
    "articles/1?fields=*,author.*",
    "articles/3?fields=*,author.*",
    "articles/99?fields=*",
    "authors/1?fields=*",
    "site_settings/1?fields=*",
];

/// Values that differ from run to run (times, ids made at random) are written as `~`.
fn steady(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| {
                    let moving = k.ends_with("_created")
                        || k.ends_with("_updated")
                        || k.starts_with("date_")
                        || k == "id" && x.is_string();
                    (k.clone(), if moving { Value::from("~") } else { steady(x) })
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(steady).collect()),
        Value::String(s) if is_uuid(s) => Value::from("~"),
        other => other.clone(),
    }
}

/// `8-4-4-4-12` hexadecimal digits.
fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && parts
            .iter()
            .all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))
}

async fn ask(env: &Env, who: &Caller, request: &str) -> String {
    let items = &env.services.items;
    let (path, q) = request.split_once('?').unwrap_or((request, ""));
    let q = query(q);
    let answer = match path.split_once('/') {
        Some((coll, id)) => items
            .get(coll, Key::read(id).unwrap_or(Key::Number(0)), &q, who)
            .await
            .map(|v| steady(&v)),
        None => items
            .list(path, &q, who)
            .await
            .map(|(d, m)| serde_json::json!({"data": steady(&d), "count": m})),
    };
    match answer {
        Ok(v) => v.to_string(),
        Err(e) => format!("ERR {e}"),
    }
}

async fn recorded(env: &Env) -> String {
    let callers = [
        ("system", Caller::system(None)),
        (
            "editor",
            env.caller("editor@example.com", EDITOR_PW)
                .await
                .unwrap_or_else(|_| Caller::anon()),
        ),
        (
            "author",
            env.caller("author@example.com", AUTHOR_PW)
                .await
                .unwrap_or_else(|_| Caller::anon()),
        ),
        ("anyone", Caller::anon()),
    ];
    let mut out = String::new();
    for (name, who) in &callers {
        for request in LISTS.iter().chain(ITEMS.iter()) {
            out.push_str(&format!(
                "{name} {request} => {}\n",
                ask(env, who, request).await
            ));
        }
    }
    out
}

fn golden_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("tests/deep_read_answers.golden.txt")
}

#[tokio::test]
async fn the_answers_of_reads_equal_the_recorded_copy() {
    with_env(true, |env| async move {
        let now = recorded(&env).await;
        headla_testroot::recorded::assert_same(&golden_path(), &now, 100);
    })
    .await;
}

#[tokio::test]
#[ignore = "writes the recorded file"]
async fn bless() {
    with_env(true, |env| async move {
        headla_testroot::recorded::bless(&golden_path(), &recorded(&env).await);
    })
    .await;
}
