//! Renaming keys (issue #2): a collection and a field with a relation, grants and a row policy are renamed from the data model
//! page, after the page has said what the rename touches. The data, the column grant and the row policy keep working for an
//! anonymous reader, the old keys answer with `Deprecation` and `Sunset` until they end, and a rename whose name is taken is
//! refused and changes nothing. The old key of a hidden column answers as a missing one.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Response, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("rename", 394)];

pub(crate) async fn api(t: &Target, token: &str, method: &'static str, path: &str, body: Value) -> Response {
    let mut r = Request::new(method, path).token(Some(token));
    if !body.is_null() {
        r = r.body(body);
    }
    t.call(r).await
}

/// Two collections with a link, one published and one draft post, and what an anonymous reader may see of them: the columns
/// `title`, `status` and `author` of the posts, and only the published ones.
async fn build(t: &Target, token: &str) -> Result<(), String> {
    let people =
        json!({"collection": "rn_people", "fields": [{"field": "name", "type": "string"}]});
    let fields = ["title", "status", "secret"].map(|f| json!({"field": f, "type": "string"}));
    let posts = json!({"collection": "rn_posts", "fields": fields});
    let link =
        json!({"kind": "m2o", "collection": "rn_posts", "related": "rn_people", "field": "author"});
    api(t, token, "POST", "/collections", people).await;
    api(t, token, "POST", "/collections", posts).await;
    api(t, token, "POST", "/relations", link).await;
    // The key of Ada as the API gave it: a UUID in a collection made without an ID type (issue #286).
    let ada = api(t, token, "POST", "/items/rn_people", json!({"name": "Ada"})).await.data()["id"].clone();
    for (title, status) in [("First", "published"), ("Second", "draft")] {
        let item = json!({"title": title, "status": status, "secret": "s", "author": ada});
        api(t, token, "POST", "/items/rn_posts", item).await;
    }
    let grant = |collection: &str, columns: Value| json!({"role": "anon", "collection": collection, "privilege": "select", "effect": "allow", "columns": columns});
    let columns = json!(["id", "title", "status", "author"]);
    let policy = json!({"role": "anon", "collection": "rn_posts", "privilege": "select", "name": "published only",
                        "using": {"status": {"_eq": "published"}}});
    for (path, body) in [
        ("/permissions", grant("rn_posts", columns)),
        ("/permissions", grant("rn_people", Value::Null)),
        ("/policies", policy),
    ] {
        let made = api(t, token, "POST", path, body).await;
        if made.status != 200 {
            return Err(format!("{path} answered {}: {}", made.status, made.text));
        }
    }
    Ok(())
}

/// What an anonymous reader gets from `path`: the status and the items.
async fn anon(t: &Target, path: &str) -> (u16, Value) {
    let a = t.call(Request::new("GET", path)).await;
    (a.status, a.data().clone())
}

/// In `scope` (the page, or the dialog of a field, which lies over the page's own section): type the new key, read what the
/// rename touches, confirm.
async fn rename_in(a: &Admin, scope: &str, to: &str) -> Result<String, String> {
    let at = |testid: &str| format!("{scope} [data-testid={testid}]");
    a.type_into(&at("rename-to"), to).await?;
    a.click(&at("rename-preview")).await?;
    a.wait(&at("rename-impact")).await?;
    let said = a.text(&at("rename-impact")).await?;
    a.click(&at("rename-confirm")).await?;
    a.wait_toast(&format!("Renamed to {to}")).await?;
    Ok(said)
}

/// The field `status` becomes `state` from its dialog: the page lists the row policy that names it.
async fn rename_field(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/rn_posts").await?;
    a.wait("[data-testid=field-edit-status]").await?;
    a.click("[data-testid=field-edit-status]").await?;
    a.wait("[data-testid=field-modal] [data-testid=rename-section]")
        .await?;
    let said = rename_in(a, "[data-testid=field-modal]", "state").await?;
    if !said.contains("published only") || !said.contains("Anonymous") {
        return Err(format!("the page said {said} about renaming status"));
    }
    Ok("the dialog listed the row policy \"published only\" before the field was renamed".into())
}

/// The collection `rn_posts` becomes `rn_articles` from its page: relation, grants and policy are listed first, and the page
/// follows the collection to its new address.
async fn rename_collection(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/rn_posts").await?;
    a.wait("[data-testid=rename-section]").await?;
    let said = rename_in(a, "main", "rn_articles").await?;
    for want in [
        "rn_posts.author points at rn_people",
        "Anonymous",
        "published only",
    ] {
        if !said.contains(want) {
            return Err(format!("the page said {said}, without \"{want}\""));
        }
    }
    a.wait_until(
        "the new address",
        "location.pathname === '/admin/model/rn_articles'",
    )
    .await?;
    Ok(
        "the page listed the relation, the grants and the row policy, then went to the new address"
            .into(),
    )
}

/// The column `title` becomes `headline`; the old key of the collection and of the field answer with a notice.
async fn what_still_works(t: &Target, token: &str) -> Result<String, String> {
    let body = json!({"to": "headline", "alias_days": 30});
    let done = api(t, token, "POST", "/fields/rn_articles/title/rename", body).await;
    if done.status != 200 {
        return Err(format!(
            "renaming title answered {}: {}",
            done.status, done.text
        ));
    }
    let read = "/items/rn_articles?fields=headline,state,author.name&sort=headline";
    let (status, items) = anon(t, read).await;
    let want = json!([{"headline": "First", "state": "published", "author": {"name": "Ada"}}]);
    if (status, &items) != (200, &want) {
        return Err(format!(
            "the renamed keys read {status} {items}, not {want}"
        ));
    }
    let (_, all) = anon(t, "/items/rn_articles?fields=*").await;
    if all
        .as_array()
        .is_some_and(|a| a.iter().any(|i| i.get("secret").is_some()))
    {
        return Err(format!("the column grant leaked `secret`: {all}"));
    }
    let uri = "/items/rn_posts?fields=title,status&filter[title][_eq]=First";
    let old = t.call(Request::new("GET", uri)).await;
    let notice = (
        old.status,
        old.header("deprecation").to_string(),
        old.header("sunset").ends_with("GMT"),
    );
    let first = json!([{"headline": "First", "state": "published"}]);
    let dated = notice.1.strip_prefix('@').is_some_and(|n| n.parse::<u64>().is_ok());
    if (notice.0, dated, notice.2) != (200, true, true) || old.data() != &first {
        return Err(format!("the old keys answered {notice:?}: {}", old.text));
    }
    Ok("an anonymous reader still sees only the published post and no secret; the old collection and field keys answered 200 with Deprecation and Sunset".into())
}

/// The hidden column `secret` gets a new key too: its old key answers the anonymous reader as a key that never existed (issue #1429).
async fn hidden_stays_hidden(t: &Target, token: &str) -> Result<String, String> {
    let body = json!({"to": "classified", "alias_days": 30});
    let done = api(t, token, "POST", "/fields/rn_articles/secret/rename", body).await;
    if done.status != 200 {
        return Err(format!("renaming secret answered {}: {}", done.status, done.text));
    }
    for place in ["fields", "sort", "aggregate[max]"] {
        let mut told = vec![];
        for name in ["secret", "nope"] {
            let uri = format!("/items/rn_articles?{place}={name}");
            let a = t.call(Request::new("GET", &uri)).await;
            let notice = a.header("deprecation").to_string();
            told.push((a.status, notice, a.text.replace(name, "")));
        }
        if told[0] != told[1] {
            return Err(format!("the old key of a hidden column told {told:?} in {place}"));
        }
    }
    Ok("the old key of a hidden column answered as a missing one".into())
}

/// The period ends (local target only: the database row is moved into the past): the old keys are unknown again.
async fn alias_ends(t: &Target) -> Result<String, String> {
    let Some(local) = t.local() else {
        return Ok("the end of the period was not tried against a remote server".into());
    };
    sqlx::query("UPDATE headla_aliases SET expires_at = now() - interval '1 second'")
        .execute(&local.db.pool)
        .await
        .map_err(|e| e.to_string())?;
    local.services.ctx.written().await;
    let gone = t.call(Request::new("GET", "/items/rn_posts")).await;
    if gone.status != 403 || !gone.header("deprecation").is_empty() {
        return Err(format!(
            "the old collection key answered {} after the period",
            gone.status
        ));
    }
    Ok("after the period the old keys answered 403 without a notice".into())
}

/// A name that is taken is refused with a message and the whole data model stays as it was.
async fn clash(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let before = api(t, token, "GET", "/model/export", Value::Null)
        .await
        .text;
    let to = json!({"to": "secret"});
    let direct = api(t, token, "POST", "/fields/rn_articles/headline/rename", to).await;
    a.goto("/admin/model/rn_articles").await?;
    a.wait("[data-testid=field-edit-headline]").await?;
    a.click("[data-testid=field-edit-headline]").await?;
    let modal = "[data-testid=field-modal]";
    a.wait(&format!("{modal} [data-testid=rename-section]"))
        .await?;
    a.type_into(&format!("{modal} [data-testid=rename-to]"), "secret")
        .await?;
    a.click(&format!("{modal} [data-testid=rename-preview]"))
        .await?;
    a.wait(&format!("{modal} [data-testid=error-alert]"))
        .await?;
    let shown = a.text(&format!("{modal} [data-testid=error-alert]")).await?;
    let after = api(t, token, "GET", "/model/export", Value::Null)
        .await
        .text;
    if direct.status != 409 || !shown.contains("already exists") || before != after {
        return Err(format!(
            "the clash answered {} and the page said \"{shown}\"; the model changed: {}",
            direct.status,
            before != after
        ));
    }
    Ok("renaming to a name in use answered 409, the dialog said so, and the data model was unchanged".into())
}

async fn clean(t: &Target, token: &str) {
    for name in ["rn_articles", "rn_posts", "rn_people"] {
        let path = format!("/collections/{name}");
        api(t, token, "DELETE", &path, Value::Null).await;
    }
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        build(t, &token).await?;
        let field = rename_field(a).await?;
        let collection = rename_collection(a).await?;
        let logged = super::rename_logged::logged_as_renamed(a, t, &token).await?;
        let works = what_still_works(t, &token).await?;
        let clashed = clash(a, t, &token).await?;
        let hidden = hidden_stays_hidden(t, &token).await?;
        let ended = alias_ends(t).await?;
        Ok(format!(
            "{field}; {collection}; {logged}; {works}; {clashed}; {hidden}; {ended}"
        ))
    }
    .await;
    clean(t, &token).await;
    result
}

pub(crate) async fn rename(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("rename", true, d),
        Err(e) => r.record("rename", false, format!("{e} (at {})", a.path().await)),
    }
}
