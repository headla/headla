//! Removing what a self-test step made (issue #729), on every path. A step names what it makes under fixed names (an email, a role
//! name, a token name, a field or a collection); before it seeds, [`leftovers`] removes what a killed run left under those names, so
//! one killed run cannot fail every run after it; the look-up and the removals together end at [`CLEAN_LIMIT`] (issue #865). After the
//! checks, [`remove`] tries every removal, also after one failed, counts only 204 (removed) and 404 (gone already) as done, reports
//! every other answer together, and gives up after [`CLEAN_LIMIT`]. [`all`] reports a step's own failure with every failed clean-up.

use crate::target::{Request, Target};
use crate::wait::CLEAN_LIMIT;
use serde_json::Value;
use std::future::Future;
use std::time::Duration;

/// What a step makes under fixed names: the emails of its people, the names of its roles, access policies, API tokens and collections, its
/// fields (collection, field) and the names of the files it uploads. A collection or a field that is not there is refused with a 403 like one the caller may not see, so each kind
/// is looked up in its list first and only what is there is removed.
#[derive(Clone, Copy, Default)]
pub struct Names<'a> {
    pub users: &'a [&'a str],
    pub roles: &'a [&'a str],
    pub tokens: &'a [&'a str],
    pub fields: &'a [(&'a str, &'a str)],
    pub collections: &'a [&'a str],
    pub files: &'a [&'a str],
    pub policies: &'a [&'a str],
}

impl Names<'static> {
    /// Nothing: the start of a step's names, `Names { users: &[..], ..Names::NONE }`.
    pub const NONE: Names<'static> = Names {
        users: &[],
        roles: &[],
        tokens: &[],
        fields: &[],
        collections: &[],
        files: &[],
        policies: &[],
    };
}

/// The lists the leftovers are looked up in, as the API answers them: users, roles, tokens, fields, collections, files and access
/// policies.
type Lists = [Value; 7];

/// Where each list of [`Lists`] is read; every file, not only the first page.
const LISTS: [&str; 7] = [
    "/users",
    "/roles",
    "/tokens",
    "/fields",
    "/collections",
    "/files?limit=-1",
    "/access-policies",
];

/// Remove, as the admin `token`, whatever `names` finds from an earlier run, at most [`CLEAN_LIMIT`] long: a list call that hangs
/// cannot hold the step either (issue #865).
pub async fn leftovers(t: &Target, token: &str, names: Names<'_>) -> Result<(), String> {
    let get = |path: &'static str| async move {
        let r = t.call(Request::new("GET", path).token(Some(token))).await;
        (r.status, r.data().clone())
    };
    let delete = |path: String| async move {
        let r = t
            .call(Request::new("DELETE", &path).token(Some(token)))
            .await;
        (r.status, r.text)
    };
    within(CLEAN_LIMIT, find_and_remove(names, get, delete)).await
}

/// [`around`] for the checks of a step that works as the administrator: `checks` gets the token, and says what failed.
pub async fn as_admin(
    t: &Target,
    names: Names<'_>,
    checks: impl AsyncFnOnce(&str) -> Result<(), String>,
) -> Vec<String> {
    let Some(token) = t.admin().await else {
        return vec!["the administrator could not sign in".into()];
    };
    let failed = async { checks(&token).await.err().into_iter().collect() };
    around(t, &token, names, failed).await
}

/// `checks` between two clean-ups of `names`: what a killed run left goes first, what the step made goes after. Returns every failure.
pub async fn around(
    t: &Target,
    token: &str,
    names: Names<'_>,
    checks: impl Future<Output = Vec<String>>,
) -> Vec<String> {
    let mut fails = vec![];
    fails.extend(leftovers(t, token, names).await.err());
    fails.extend(checks.await);
    fails.extend(leftovers(t, token, names).await.err());
    fails
}

/// Read with `get` only the lists the kinds of `names` need, then ask `delete` to remove what they hold under those names. A list
/// that is not answered with 200 fails the whole clean-up before anything is removed.
async fn find_and_remove<G, GF, D, DF>(names: Names<'_>, get: G, delete: D) -> Result<(), String>
where
    G: Fn(&'static str) -> GF,
    GF: Future<Output = (u16, Value)>,
    D: Fn(String) -> DF,
    DF: Future<Output = (u16, String)>,
{
    let wanted = [
        names.users.is_empty(),
        names.roles.is_empty(),
        names.tokens.is_empty(),
        names.fields.is_empty(),
        names.collections.is_empty(),
        names.files.is_empty(),
        names.policies.is_empty(),
    ];
    let mut lists: Lists = Default::default();
    for ((list, path), empty) in lists.iter_mut().zip(LISTS).zip(wanted) {
        if empty {
            continue;
        }
        match get(path).await {
            (200, rows) => *list = rows,
            (s, _) => {
                return Err(format!(
                    "the leftovers could not be listed: GET {path} answered {s}"
                ))
            }
        }
    }
    remove_each(leftover_paths(names, &lists), delete).await
}

/// `done` (a step's checks) with the failures of its `cleanups`: the step's own failure first, then every failed clean-up, joined;
/// none is dropped because an earlier one failed (issue #865).
pub fn all<T>(
    done: Result<T, String>,
    cleanups: impl IntoIterator<Item = Result<(), String>>,
) -> Result<T, String> {
    let failed: Vec<String> = cleanups.into_iter().filter_map(Result::err).collect();
    match done {
        Ok(v) if failed.is_empty() => Ok(v),
        Ok(_) => Err(failed.join("; ")),
        Err(e) => Err(std::iter::once(e)
            .chain(failed)
            .collect::<Vec<_>>()
            .join("; ")),
    }
}

/// Remove every path as the admin `token`, at most [`CLEAN_LIMIT`] long; see [`remove_each`].
pub async fn remove(t: &Target, token: &str, paths: Vec<String>) -> Result<(), String> {
    within(
        CLEAN_LIMIT,
        remove_each(paths, |path: String| async move {
            let r = t
                .call(Request::new("DELETE", &path).token(Some(token)))
                .await;
            (r.status, r.text)
        }),
    )
    .await
}

/// The paths that remove what `names` finds in `lists`, in the order a removal needs: a token or a person holds a role, a role
/// holds an access policy, and a field is gone with its collection.
fn leftover_paths(
    names: Names<'_>,
    [users, roles, tokens, fields, collections, files, policies]: &Lists,
) -> Vec<String> {
    let rows = |list: &Value| list.as_array().cloned().unwrap_or_default();
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_string();
    let by = |list: &Value, column: &str, wanted: &[&str], base: &str| -> Vec<String> {
        rows(list)
            .iter()
            .filter(|row| wanted.contains(&text(row, column).as_str()))
            .filter_map(|row| key(&row["id"]).map(|id| format!("{base}/{id}")))
            .collect()
    };
    // A removed token stays in the list as revoked: it is not a leftover.
    let live: Value = rows(tokens)
        .into_iter()
        .filter(|row| row["status"] != "revoked")
        .collect();
    let mut paths = by(&live, "name", names.tokens, "/tokens");
    paths.extend(by(users, "email", names.users, "/users"));
    paths.extend(by(roles, "name", names.roles, "/roles"));
    paths.extend(by(policies, "name", names.policies, "/access-policies"));
    let there = |list: &Value, row_is: &dyn Fn(&Value) -> bool| rows(list).iter().any(row_is);
    for (c, f) in names.fields {
        if !names.collections.contains(c)
            && there(fields, &|row| {
                text(row, "collection") == *c && text(row, "field") == *f
            })
        {
            paths.push(format!("/fields/{c}/{f}"));
        }
    }
    for c in names.collections {
        if there(collections, &|row| text(row, "collection") == *c) {
            paths.push(format!("/collections/{c}"));
        }
    }
    // After the collections, whose items may use the files.
    paths.extend(by(files, "filename", names.files, "/files"));
    paths
}

/// The key of a row as it goes in a path: a text key as it is, a numbered one (a file's) as its number.
fn key(id: &Value) -> Option<String> {
    id.as_str()
        .map(String::from)
        .or_else(|| id.as_i64().map(|n| n.to_string()))
}

/// `clean`, or a fault once `limit` passes: a removal that hangs cannot hold the step.
async fn within(
    limit: Duration,
    clean: impl Future<Output = Result<(), String>>,
) -> Result<(), String> {
    tokio::time::timeout(limit, clean)
        .await
        .unwrap_or_else(|_| {
            Err(format!(
                "the clean-up did not finish in {} s",
                limit.as_secs().max(1)
            ))
        })
}

/// Ask `delete` to remove every path, also after one failed, and report every failure together. Only 204 (removed) and 404 (gone
/// already) are done: a 403 leaves the thing in place (issue #729).
async fn remove_each<F, Fut>(paths: Vec<String>, delete: F) -> Result<(), String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = (u16, String)>,
{
    let mut failed = Vec::new();
    for path in paths {
        let (status, text) = delete(path.clone()).await;
        if status != 204 && status != 404 {
            failed.push(format!("{path}: {status} {text}"));
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the clean-up could not remove {}",
            failed.join("; ")
        ))
    }
}

#[cfg(test)]
#[path = "clean_tests.rs"]
mod tests;
