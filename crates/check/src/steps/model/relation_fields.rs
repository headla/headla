//! Relation fields with many items (issue #217): stories that have topics through a junction collection (a many-to-many) and
//! replies that point back (a one-to-many). The many-to-many is made in the data model dialog with the field it shows; an
//! item is saved from the form with a tag picker and a list picker, the API reads the item back through both fields, the
//! table shows the topics, and a topic taken off in the form is gone after the save. A rule then locks the topics (issue #1296), and the
//! Rules tab of each kind of link offers only what the server accepts (issue #1438). The collections are cleaned away.

use super::ui;
use crate::steps::prelude::*;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[StepInfo] = &[StepInfo::new("relation-fields", 391)];

/// The collections, the many-to-many through the dialog, the one-to-many through the API, and the items to pick from.
async fn build(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    for (name, field) in [
        ("stories", "title"),
        ("topics", "name"),
        ("replies", "text"),
    ] {
        // Number keys: this step opens items by their counter (1, 2, …); a collection without an ID type gets random UUIDs (issue #286).
        let body = json!({"collection": name, "meta": {"id_type": "number"}, "fields": [{"field": field, "type": "string"}]});
        t.data(token, "POST", "/collections", body).await;
    }
    a.goto("/admin/model/stories").await?;
    a.wait("[data-testid=fields-table]").await?;
    let alias = Some(("relation-alias-m2m", "topics"));
    let (said, sql) = ui::relation(a, "m2m", "topics", alias).await?;
    if !sql.contains("CREATE TABLE \"stories_topics\"") {
        return Err(format!("the many-to-many dialog shows SQL {sql}"));
    }
    ui::save(a).await?;
    let one = json!({"kind": "o2m", "collection": "stories", "related": "replies", "field": "story", "alias": "replies"});
    t.data(token, "POST", "/relations", one).await;
    let person = json!({"field": "owner", "type": "uuid", "schema": {"foreign_key_table": "users"}});
    t.data(token, "POST", "/fields/replies", person).await;
    for name in ["news", "rust", "web"] {
        t.data(token, "POST", "/items/topics", json!({"name": name})).await;
    }
    for text in ["first", "second"] {
        t.data(token, "POST", "/items/replies", json!({"text": text})).await;
    }
    let field = t.data(token, "GET", "/fields/stories/topics", Value::Null).await;
    if field["meta"]["kind"] != json!(["m2m"]) || field["meta"]["control"] != "tag-picker" {
        return Err(format!("the field the dialog made is {field}"));
    }
    let refused = plain_field_refuses_a_link(t, token).await?;
    Ok(format!(
        "the dialog said \"{said}\" and made the junction stories_topics and the field topics; {refused}"
    ))
}

/// A field that is not a relation takes no relation-only property (issue #519): the API refuses `on_delete` on it with a 422 that
/// names it, and no field is made, instead of making a plain field and dropping the property. A collection named on such a field
/// is refused with a 400 (issue #516, `crates/server/tests/relation_fields.rs`).
async fn plain_field_refuses_a_link(t: &Target, token: &str) -> Result<String, String> {
    let body = json!({"field": "writer", "type": "uuid", "schema": {"on_delete": "CASCADE"}});
    let r = t
        .call(Request::new("POST", "/fields/stories").token(Some(token)).body(body))
        .await;
    let problem = r.body.unwrap_or(Value::Null);
    let named = &problem["errors"][0]["field"];
    if r.status != 422 || problem["code"] != "PROPERTY_NOT_APPLICABLE" || named != "on_delete" {
        return Err(format!("a uuid field with on_delete answered {}: {problem}", r.status));
    }
    let fields = t.data(token, "GET", "/fields/stories", Value::Null).await;
    if fields.to_string().contains("\"writer\"") {
        return Err("the refused field was made all the same".into());
    }
    Ok("a uuid field with on_delete was refused with 422 naming on_delete".into())
}

/// A new story with two topics and one reply, picked in the form.
async fn fill_in(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/stories").await?;
    a.click("button[aria-label='New item']").await?;
    a.wait("[data-testid=field-topics-open]").await?;
    a.type_into("[data-testid=field-title]", "Self-test story")
        .await?;
    a.click("[data-testid=field-topics-open]").await?;
    for key in ["1", "2"] {
        let option = format!(".popover [role=option][data-value=\"{key}\"]");
        a.wait(&option).await?;
        a.click(&option).await?;
    }
    a.press("Escape").await?;
    a.click("[data-testid=field-replies-2]").await?;
    a.click("[data-testid=save]").await?;
    a.wait_until(
        "the new story in the table",
        "document.querySelector('[data-testid=item-count]')?.innerText === '1 item'",
    )
    .await
}

/// The API has the story with its topics and reply, and the table shows the topics.
async fn saved(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let uri = "/items/stories?fields=title,topics.name,replies.text";
    let read = t.data(token, "GET", uri, Value::Null).await;
    let want = json!([{"title": "Self-test story", "topics": [{"name": "news"}, {"name": "rust"}], "replies": [{"text": "second"}]}]);
    if read != want {
        return Err(format!("the API gives {read}"));
    }
    let row = a.text("[data-testid=item-row]").await?;
    if !row.contains("news") || !row.contains("rust") {
        return Err(format!("the table row says \"{row}\""));
    }
    Ok("one request saved the story with two topics and a reply, and the table row lists the topics".into())
}

/// Open the story, take one topic off with its remove button, save, and read the API again.
async fn take_off(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/content/stories/1").await?;
    a.wait("[data-testid=field-topics-remove-1]").await?;
    a.click("[data-testid=field-topics-remove-1]").await?;
    a.click("[data-testid=save]").await?;
    for _ in 0..60 {
        let read = t.data(token,
            "GET",
            "/items/stories?fields=topics.name",
            Value::Null,
        )
        .await;
        if read == json!([{"topics": [{"name": "rust"}]}]) {
            return Ok("taking news off in the form left only rust after the save".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("the topic that was taken off is still linked".into())
}

/// The box that picks what the first rule does.
const RULE_ACTION: &str = "[data-testid=rule-0-action]";

/// What is wrong with the look of the first rule: a part that starts above the end of the part before it or reaches past the rule, a
/// text that is cut off, or a box for text that is empty and does not say what goes in it. Empty when nothing is.
const RULE_FAULTS: &str = "(() => { const rule = document.querySelector('[data-testid=rule-0]'); if (!rule) return 'no rule'; \
    const r = rule.getBoundingClientRect(), parts = [...rule.children].map((e) => e.getBoundingClientRect()); \
    const over = parts.findIndex((p, i) => (i > 0 && p.top < parts[i - 1].bottom) || p.left < r.left - 1 || p.right > r.right + 1); \
    const cut = [...rule.querySelectorAll('button, .select-trigger, .select-trigger *, label')].find((e) => e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0); \
    const bare = [...rule.querySelectorAll('input.input')].find((e) => !e.value && !e.placeholder); \
    return over >= 0 ? `part ${over} overlaps` : cut ? `cut off: ${cut.innerText}` : bare ? `no hint in ${bare.dataset.testid}` : ''; })()";

/// The Rules tab of a link offers the actions `wanted` and no other, the link has no Formula option, and a rule looks right on a phone
/// and a wide window. The rule is left open in the field sheet; its action is `RULE_ACTION`.
async fn rules_tab(a: &Admin, (collection, field): (&str, &str), wanted: &str) -> Result<(), String> {
    a.goto(&format!("/admin/model/{collection}")).await?;
    let edit = format!("[data-testid=field-edit-{field}]");
    a.wait(&edit).await?;
    a.click(&edit).await?;
    a.wait("[data-testid=field-tab-rules]").await?;
    if a.count("[data-testid=field-formula]").await != 0 {
        return Err(format!("the link {field} offers a formula"));
    }
    a.click("[data-testid=field-tab-rules]").await?;
    a.click("[data-testid=rule-add]").await?;
    a.wait(RULE_ACTION).await?;
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        a.settled().await?;
        let faults: String = a.eval(RULE_FAULTS).await?;
        if !faults.is_empty() {
            return Err(format!("the rule at {w} px: {faults}"));
        }
        a.click(RULE_ACTION).await?;
        a.wait(".popover [role=option]").await?;
        let offered: String = a
            .eval("[...document.querySelectorAll('.popover [role=option]')].map((o) => o.innerText.trim()).join(', ')")
            .await?;
        if offered != wanted {
            return Err(format!("a rule of the link {field} offers {offered}"));
        }
        if let Some(file) = crate::env::review_shot(&format!("link-rules-{field}-{w}")) {
            a.settled().await?;
            a.screenshot(&file).await?;
        }
        a.press("Escape").await?;
    }
    Ok(())
}

/// The lock saved in the Rules tab lets the form save the story with the same topics, and the API refuses other ones (issue #1296).
async fn lock(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    // A link with a column can be required too; none can be given a value (issue #1438).
    for link in ["story", "owner"] {
        rules_tab(a, ("replies", link), "Show, Required, Read-only, Valid when").await?;
    }
    rules_tab(a, ("stories", "topics"), "Show, Read-only, Valid when").await?;
    a.choose(RULE_ACTION, "readonly").await?;
    a.choose("[data-testid=rule-0-when-field]", "title").await?;
    a.type_into("[data-testid=rule-0-when-value]", "Self-test story").await?;
    a.click("[data-testid=field-save]").await?;
    a.wait_until("the field sheet to close", "!document.querySelector('[data-testid=field-modal]')").await?;

    a.goto("/admin/content/stories/1").await?;
    a.wait("[data-testid=field-topics]").await?;
    if a.count("[data-testid=field-topics-remove-2]").await != 0 {
        return Err("a locked topic can be taken off in the form".into());
    }
    for (body, status) in [(json!({"topics": [1, 2]}), 400), (json!({"topics": null}), 400), (json!({"topics": [2]}), 200)] {
        let write = Request::new("PATCH", "/items/stories/1").token(Some(token)).body(body.clone());
        let answer = t.call(write).await;
        if answer.status != status {
            return Err(format!("{body} on the locked topics answered {}: {:?}", answer.status, answer.body));
        }
    }
    a.type_into("[data-testid=field-title]", " again").await?;
    a.click("[data-testid=save]").await?;
    a.wait_until("the table", "location.pathname === '/admin/content/stories'").await?;
    let read = t.data(token, "GET", "/items/stories?fields=title,topics.name", Value::Null).await;
    if read != json!([{"title": "Self-test story again", "topics": [{"name": "rust"}]}]) {
        return Err(format!("after a save with locked topics the API gives {read}"));
    }
    Ok("a rule of the topics offers Show, Read-only and Valid when, one of a link with a column Required too; locked, they keep their links while the title is saved".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.then_drop(&["stories_topics", "replies", "stories", "topics"], async |token| {
        let made = build(a, t, token).await?;
        fill_in(a).await?;
        let saved = saved(a, t, token).await?;
        let off = take_off(a, t, token).await?;
        let locked = lock(a, t, token).await?;
        Ok(format!("{made}; {saved}; {off}; {locked}"))
    })
    .await
}

pub(crate) async fn relation_fields(a: &Admin, t: &Target, r: &mut Report) {
    let done = run(a, t).await;
    a.resize(1280, 800).await.ok();
    match done {
        Ok(d) => r.record("relation-fields", true, d),
        Err(e) => r.record(
            "relation-fields",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
