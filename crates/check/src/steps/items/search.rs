//! Issue #105 over the API: the search box of a list finds each word in some field, a UUID, a number, a day (with the year last in the order of
//! the person, issue #292) and yes or no by what they are, leaves
//! out a field that is switched off (a hidden one by default), and never looks in a column the caller may not read. The collection this step makes is
//! removed again.

use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("search-types", 533, |c, r| { check(c.target, r).await });

const COLLECTION: &str = "selftest_search";
const ID_A: &str = "3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc22";


/// The collection, with a row that has something for each kind of term.
async fn make(t: &Target, tok: Option<&str>) -> Result<(), String> {
    let fields = json!([
        {"field": "title", "type": "string"},
        {"field": "ref", "type": "uuid"},
        {"field": "n", "type": "integer"},
        {"field": "seen", "type": "dateTime"},
        {"field": "live", "type": "boolean"},
        {"field": "token", "type": "string", "meta": {"hidden": true}}
    ]);
    let made = t.send(tok,
        "POST",
        "/collections",
        // Number keys: this step compares the keys of the items it finds as numbers (issue #286).
        json!({"collection": COLLECTION, "meta": {"id_type": "number"}, "fields": fields}),
    )
    .await;
    let rows = [
        json!({"title": "Getting started with headless content", "ref": ID_A, "n": 42, "seen": "2026-11-29T10:30:00Z", "live": true, "token": "reset-abc123"}),
        // Dated 4 March: `03/04/2026` finds it in the en-US order (month first) and not in the en-GB order (3 April).
        json!({"title": "Content that is headless", "n": 7, "seen": "2026-03-04T09:00:00Z", "live": false}),
    ];
    let mut status = made.status;
    for row in rows {
        status = status.max(
            t.send(tok, "POST", &format!("/items/{COLLECTION}"), row)
                .await
                .status,
        );
    }
    if status >= 300 {
        return Err(format!("the collection could not be made: {}", made.text));
    }
    Ok(())
}

async fn found(t: &Target, tok: Option<&str>, search: &str) -> Vec<i64> {
    found_in(t, tok, search, "").await
}

/// What `search` finds with more parameters (`&locale=en-US`).
async fn found_in(t: &Target, tok: Option<&str>, search: &str, more: &str) -> Vec<i64> {
    let q = headla_testkit::http::query_value(search);
    let r = t.send(tok,
        "GET",
        &format!("/items/{COLLECTION}?fields=id&sort=id&search={q}{more}"),
        Value::Null,
    )
    .await;
    r.data()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["id"].as_i64())
        .collect()
}

/// What each kind of term finds.
async fn terms(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) {
    let cases: [(&str, &[i64]); 9] = [
        ("headless content", &[1, 2]),
        ("\"headless content\"", &[1]),
        ("headless zebra", &[]),
        (ID_A, &[1]),
        ("42", &[1]),
        ("2026-11-29", &[1]),
        ("yes", &[1]),
        ("no", &[2]),
        ("abc123", &[]),
    ];
    for (search, want) in cases {
        let got = found(t, tok, search).await;
        if got != want {
            fails.push(format!("search {search:?} found {got:?}, wanted {want:?}"));
        }
    }
}

/// Issue #292: a day with the year last is read in the order of the person: the `locale` of the request, else the language they chose. A
/// locale that is not a language tag is refused, in the list and in the search of every collection.
async fn days_in_order(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) {
    let cases: [(&str, &str, &[i64]); 5] = [
        ("11/29/2026", "&locale=en-US", &[1]),
        ("29/11/2026", "&locale=en-GB", &[1]),
        ("11/29/2026", "&locale=en-GB", &[]),
        ("03/04/2026", "&locale=en-US", &[2]),
        ("03/04/2026", "&locale=en-GB", &[]),
    ];
    for (search, more, want) in cases {
        let got = found_in(t, tok, search, more).await;
        if got != want {
            fails.push(format!("search {search:?} with {more:?} found {got:?}, wanted {want:?}"));
        }
    }
    let prefs = "/users/me/preferences";
    let before = t.send(tok, "GET", prefs, Value::Null).await.data()["language"].clone();
    t.send(tok, "PATCH", prefs, json!({"language": "en-GB"})).await;
    let chosen = found(t, tok, "29/11/2026").await;
    let named = found_in(t, tok, "11/29/2026", "&locale=en-US").await;
    t.send(tok, "PATCH", prefs, json!({"language": before})).await;
    if chosen != [1] || named != [1] {
        fails.push(format!("with en-GB chosen, 29/11/2026 found {chosen:?} and 11/29/2026 with locale en-US found {named:?}; wanted [1] for both"));
    }
    let everywhere = t.send(tok, "GET", "/search?search=11%2F29%2F2026&locale=en-US", Value::Null).await;
    if !everywhere.text.contains(COLLECTION) {
        fails.push(format!("the search of every collection did not find 11/29/2026 for en-US: {}", everywhere.text));
    }
    for path in [format!("/items/{COLLECTION}?search=x&locale=en_US"), "/search?search=x&locale=%3Cb%3E".to_string()] {
        let status = t.send(tok, "GET", &path, Value::Null).await.status;
        if status != 400 {
            fails.push(format!("{path} answered {status}, wanted 400"));
        }
    }
}

/// The field switch: a hidden field is off, and switching it on and off again changes what is found.
async fn switch(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) {
    let field = |on: bool| json!({"meta": {"searchable": on}});
    let path = format!("/fields/{COLLECTION}/token");
    let before = t.send(tok, "GET", &path, Value::Null).await.data()["meta"]["searchable"].clone();
    t.send(tok, "PATCH", &path, field(true)).await;
    let on = found(t, tok, "abc123").await;
    t.send(tok, "PATCH", &path, field(false)).await;
    let off = found(t, tok, "abc123").await;
    if before != json!(false) || on != [1] || !off.is_empty() {
        fails.push(format!(
            "the switch of a hidden field: default {before}, on found {on:?}, off found {off:?}"
        ));
    }
}

/// A role that may read two columns matches through those and no others (the server is in the process, so the role is made through its services).
async fn columns(t: &Target, fails: &mut Vec<String>) {
    use headla::libs::core::{Caller, Query};
    let Some(local) = t.local() else { return };
    let (roles, items) = (&local.services.roles, &local.services.items);
    let sys = Caller::system(None);
    let Ok(id) = roles
        .create("Search titles only", "check", &sys)
        .await
    else {
        fails.push("the role could not be made".into());
        return;
    };
    let readable = Some(vec!["id".to_string(), "title".to_string()]);
    let granted = roles
        .set_grant(&id, COLLECTION, "select", Some("allow"), readable, &sys)
        .await;
    let mut reader = Caller::anon();
    (reader.token, reader.roles) = (Some("check".into()), vec![id.clone()]);
    let seen = |search: &str| {
        let q = Query {
            fields: vec!["id".into()],
            search: Some(search.into()),
            ..Default::default()
        };
        let (items, who) = (items, reader.clone());
        async move {
            items
                .list(COLLECTION, &q, &who)
                .await
                .map(|(d, _)| d.as_array().map_or(0, Vec::len))
        }
    };
    let (title, number) = (seen("headless").await, seen("42").await);
    let _ = roles.delete(&id, &sys).await;
    if granted.is_err() || title.as_ref().ok() != Some(&2) || number.as_ref().ok() != Some(&0) {
        fails.push(format!("a role that reads the title only found {title:?} by a title word and {number:?} by a number (grant {granted:?})"));
    }
}

pub async fn check(t: &Target, r: &mut Report) {
    let admin = t.admin().await;
    let tok = admin.as_deref();
    let mut fails = vec![];
    match make(t, tok).await {
        Ok(()) => {
            terms(t, tok, &mut fails).await;
            days_in_order(t, tok, &mut fails).await;
            switch(t, tok, &mut fails).await;
            columns(t, &mut fails).await;
        }
        Err(e) => fails.push(e),
    }
    t.send(tok,
        "DELETE",
        &format!("/collections/{COLLECTION}"),
        Value::Null,
    )
    .await;
    r.record_fails("search-types", &fails, "several words each found in some field and a quoted phrase as it is; a UUID, a number, a day and yes or no found by what they are; a day with the year last read in the order of the locale or the chosen language, a wrong locale refused; a hidden field is not searched until it is switched on, and off again; a role that reads two columns matches through those only");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step on a fresh in-process demo server: it passes, and the collection it made is gone.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis); the self-test runs it"]
    async fn the_search_types_step_passes_on_a_fresh_server_and_its_collection_is_gone() {
        let (target, admin) = crate::runner::passes_on_a_fresh_server("search-types", check).await;
        let collections = target.send(admin.as_deref(),
            "GET",
            "/collections",
            Value::Null,
        )
        .await;
        assert!(
            !collections.text.contains(COLLECTION),
            "{}",
            collections.text
        );
    }
}
