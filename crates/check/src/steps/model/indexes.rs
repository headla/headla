//! Indexes (issue #222): a field is indexed from its dialog (the switch is there for a number and not for long text, the SQL preview
//! shows `CREATE INDEX`, the field list shows an "indexed" badge), several fields are indexed from the Indexes card (the fields in
//! order, the SQL first), the database really has the indexes and the planner uses the one on several fields for a list that
//! filters and sorts, and an index is dropped from the card. The API refuses an index on one field.

use crate::steps::prelude::*;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[StepInfo] = &[StepInfo::new("indexes", 396)];

const SWITCH: &str = "[data-testid=field-index]";

/// Is the Index switch of the open dialog on?
async fn on(a: &Admin) -> Result<bool, String> {
    a.eval::<bool>(&format!(
        "document.querySelector({SWITCH:?}).getAttribute('aria-checked') === 'true'"
    ))
    .await
}

/// A number field with an index, from its dialog: the switch is off at first, is not there for long text, the preview says
/// `CREATE INDEX`, and the list shows the badge.
async fn field_index(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/model/ix_posts").await?;
    a.wait("[data-testid=fields-table]").await?;
    a.click("[data-testid=new-field]").await?;
    a.choose("[data-testid=field-type]", "text").await?;
    a.frames(3).await?;
    if a.count("[data-testid=field-index-option]").await != 0 {
        return Err("long text is offered an index".into());
    }
    a.click("[data-testid=field-modal] .modal-foot .btn-default")
        .await?;
    a.wait_until(
        "the dialog to close",
        "!document.querySelector('[data-testid=field-modal]')",
    )
    .await?;
    a.click("[data-testid=new-field]").await?;
    a.type_into("[data-testid=field-name]", "rank").await?;
    a.choose("[data-testid=field-type]", "integer").await?;
    a.wait(SWITCH).await?;
    if on(a).await? {
        return Err("the Index switch of a new number field is on".into());
    }
    a.click(SWITCH).await?;
    if !on(a).await? {
        return Err("a press did not turn the Index switch on".into());
    }
    a.click("[data-testid=field-modal] .modal-foot [data-testid=field-preview]")
        .await?;
    a.wait("[data-testid=sql-preview]").await?;
    let sql = a.text("[data-testid=sql-preview]").await?;
    if !sql.contains("CREATE INDEX") || !sql.contains("\"rank\"") {
        return Err(format!("the preview says: {sql}"));
    }
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await?;
    a.wait_until(
        "the badge in the list",
        "[...document.querySelectorAll('[data-testid=field-row]')].some(r => r.dataset.id === 'rank' && r.querySelector('[data-testid=badge-indexed]'))",
    )
    .await?;
    let field = t.data(token, "GET", "/fields/ix_posts/rank", Value::Null).await;
    if field["schema"]["is_indexed"] != true {
        return Err(format!("the API says the field is {field}"));
    }
    Ok("the switch is off at first and absent for long text; the preview showed CREATE INDEX and the list got the badge".into())
}

/// An index on `status` then `views` from the Indexes card, after its SQL.
async fn several(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/model/ix_posts").await?;
    a.wait("[data-testid=indexes-table]").await?;
    a.click("[data-testid=new-index]").await?;
    // One box to begin with, and Create waits for two fields.
    if a.count("[data-testid=index-field-1]").await != 0 || !a.eval::<bool>("document.querySelector('[data-testid=index-create]').disabled").await? {
        return Err("the new index does not start with one box and Create waiting".into());
    }
    a.choose("[data-testid=index-field-0]", "status").await?;
    a.wait("[data-testid=index-problem]").await?;
    a.click("[data-testid=index-add-field]").await?;
    // A field is chosen once: the second box does not offer `status`.
    a.click("[data-testid=index-field-1]").await?;
    a.wait(".popover [role=option]").await?;
    let offered: Vec<String> = a
        .eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)")
        .await?;
    if offered.iter().any(|f| f == "status") || !offered.iter().any(|f| f == "views") {
        return Err(format!("the second box offers {offered:?}"));
    }
    a.click(".popover [role=option][data-value=views]").await?;
    a.wait_until(
        "Create once two fields are chosen",
        "!document.querySelector('[data-testid=index-create]').disabled",
    )
    .await?;
    a.click("[data-testid=index-advanced]").await?;
    a.click("[data-testid=index-preview]").await?;
    a.wait("[data-testid=sql-preview]").await?;
    let sql = a.text("[data-testid=sql-preview]").await?;
    if !sql.contains("(\"status\" NULLS FIRST, \"views\" NULLS FIRST)") {
        return Err(format!("the preview says: {sql}"));
    }
    a.click("[data-testid=index-create]").await?;
    a.wait_toast("Index made").await?;
    a.wait_until(
        "the index in the card",
        "[...document.querySelectorAll('[data-testid=index-row]')].some(r => r.innerText.includes('Status, Views'))",
    )
    .await?;
    // Made too narrow for its labels, the cell ends in dots, and its tooltip says the labels once (issue #1980).
    const FIELDS: &str = "[data-testid=index-row] > .dt-cell > span";
    let dots: bool = a.eval(&format!("(() => {{ const s = document.querySelector('{FIELDS}'); s.style.maxWidth = '3rem'; return !s.children.length && s.scrollWidth > s.clientWidth && getComputedStyle(s).display !== 'flex' && getComputedStyle(s).textOverflow === 'ellipsis'; }})()")).await?;
    if !dots {
        return Err("a list of fields too long for its cell is cut without dots".into());
    }
    a.hover(FIELDS).await?;
    a.wait_until("the labels in the tooltip", "document.querySelector('[data-testid=tooltip]')?.innerText.trim() === 'Status, Views'").await?;
    a.eval::<bool>(&format!("(() => {{ document.querySelector('{FIELDS}').style.maxWidth = ''; return true; }})()")).await?;
    a.mouse_away().await?;
    let listed = t.data(token, "GET", "/indexes/ix_posts", Value::Null).await;
    if listed[0]["fields"] != json!(["status", "views"]) {
        return Err(format!("the API lists {listed}"));
    }
    Ok("the card made an index on status then views after showing its SQL".into())
}

/// The Delete action of an index row is a real button (a border and the trash icon) at the right edge of its row (issue #468).
async fn delete_button(a: &Admin, size: &str) -> Result<(), String> {
    let ok: bool = a
        .eval("(() => { const b = document.querySelector('[data-testid=index-delete]'); const r = b.closest('[data-testid=index-row]').getBoundingClientRect(); const x = b.getBoundingClientRect(); return parseFloat(getComputedStyle(b).borderTopWidth) > 0 && !!b.querySelector('svg') && r.right - x.right < 24; })()")
        .await?;
    if ok { Ok(()) } else { Err(format!("at {size} the Delete of an index row is not a bordered button with an icon at the row's right edge")) }
}

/// The Indexes card on a phone (issue #468): every header title it draws shows whole (no cut text, no "…"), the title of the database
/// name is not drawn, and the fields stay; a picture at 390 and 1440 px in `shots/review-468`.
async fn phone_header(a: &Admin) -> Result<String, String> {
    const HEADS: &str = "(() => { const t = document.querySelector('[data-testid=indexes-table]'); return [...t.querySelectorAll('.dt-head-row .dt-cell')].filter(h => getComputedStyle(h).display !== 'none' && h.getBoundingClientRect().width > 1).map(h => { const parts = [h, ...h.querySelectorAll('*')]; const cut = parts.some(e => e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1); return [h.innerText.trim(), cut]; }); })()";
    const SHOTS: &str = "shots/review-468";
    std::fs::create_dir_all(SHOTS).map_err(|e| e.to_string())?;
    a.goto("/admin/model/ix_posts").await?;
    a.wait("[data-testid=indexes-table]").await?;
    // The summary panel (open from an earlier step) dims the page on a phone: close it.
    if a.count("[data-testid=toggle-aside].active").await != 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    const CARD: &str = "document.querySelector('[data-testid=indexes-table]')";
    a.resize(1440, 900).await?;
    a.settled().await?;
    a.screenshot_of(CARD, std::path::Path::new(&format!("{SHOTS}/indexes-1440.png"))).await?;
    delete_button(a, "1440 px").await?;
    // The phone part runs in its own block: the browser is put back to 1440 px on every exit path, an error too.
    let phone = async {
        a.resize(390, 844).await?;
        a.settled().await?;
        let heads: Vec<(String, bool)> = a.eval(HEADS).await?;
        a.screenshot_of(CARD, std::path::Path::new(&format!("{SHOTS}/indexes-390.png"))).await?;
        delete_button(a, "390 px").await?;
        Ok::<_, String>(heads)
    }
    .await;
    a.resize(1440, 900).await?;
    let heads = phone?;
    let cut: Vec<&str> = heads.iter().filter(|h| h.1).map(|h| h.0.as_str()).collect();
    let words: Vec<&str> = heads.iter().map(|h| h.0.as_str()).collect();
    if !cut.is_empty() || !words.iter().any(|w| w.starts_with("Fields")) || words.iter().any(|w| w.starts_with("Name")) {
        return Err(format!("the Indexes header on a phone draws {words:?}, cut off: {cut:?}"));
    }
    Ok(format!("on a phone the Indexes header draws {words:?}, none cut off"))
}

/// The database has the indexes (the trigram and full-text indexes of search are not counted: they are the search's, see issues #105 and #29), and a list that filters on `status` and sorts by `views` plans an index scan (local only).
async fn planner(t: &Target) -> Result<String, String> {
    let Some(local) = t.local() else {
        return Ok("the planner was not asked of a remote server".into());
    };
    let pool = &local.db.pool;
    let defs: Vec<String> = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'ix_posts' AND indexname NOT LIKE '%_pkey' AND indexname NOT LIKE 'headla_trgm_%' AND indexname NOT LIKE 'headla_fts_%'",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    if defs.len() != 2
        || !defs
            .iter()
            .any(|d| d.contains("(status NULLS FIRST, views NULLS FIRST)"))
    {
        return Err(format!("the table has the indexes {defs:?}"));
    }
    let fill = "INSERT INTO ix_posts (status, views, body, rank) SELECT CASE WHEN g % 50 = 0 THEN 'published' ELSE 'draft' END, (g * 7919) % 100000, 'x', g FROM generate_series(1, 20000) g";
    sqlx::query(fill)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    sqlx::query("ANALYZE ix_posts")
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    let plan: Vec<String> = sqlx::query_scalar(
        "EXPLAIN SELECT id FROM ix_posts WHERE status = 'published' ORDER BY views DESC NULLS LAST, id ASC LIMIT 20",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let plan = plan.join(" ");
    if !plan.contains("Index") || plan.contains("Seq Scan") {
        return Err(format!("the list is planned as: {plan}"));
    }
    Ok("the table has both indexes and a list that filters and sorts is planned with an index scan".into())
}

/// The index on several fields is deleted from the card; the API refuses an index on one field.
async fn drop_and_refuse(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/model/ix_posts").await?;
    a.wait("[data-testid=index-delete]").await?;
    a.click("[data-testid=index-delete]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_toast("Index deleted").await?;
    a.wait_until(
        "the card to be empty",
        "document.querySelectorAll('[data-testid=index-row]').length === 0",
    )
    .await?;
    let one = Request::new("POST", "/indexes/ix_posts")
        .token(Some(token))
        .body(json!({"fields": ["status"]}));
    let refused = t.call(one).await;
    if refused.status != 400 {
        return Err(format!("an index on one field answered {}", refused.status));
    }
    Ok(
        "an index was deleted from the card and an index on one field was refused with a 400"
            .into(),
    )
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let fields = json!([{"field": "status", "type": "string"}, {"field": "views", "type": "integer"}, {"field": "body", "type": "text"}]);
    t.data(&token,
        "POST",
        "/collections",
        // Number keys: the planner check fills the table with rows that take their key from the counter (issue #286).
        json!({"collection": "ix_posts", "meta": {"id_type": "number"}, "fields": fields}),
    )
    .await;
    let result = async {
        let own = field_index(a, t, &token)
            .await
            .map_err(|e| format!("the field dialog: {e}"))?;
        let many = several(a, t, &token)
            .await
            .map_err(|e| format!("the indexes card: {e}"))?;
        let phone = phone_header(a)
            .await
            .map_err(|e| format!("the indexes card on a phone: {e}"))?;
        let cue = super::index_cue::phone_cue(a)
            .await
            .map_err(|e| format!("the pinned edge of the Indexes card: {e}"))?;
        let plan = planner(t).await.map_err(|e| format!("the planner: {e}"))?;
        let gone = drop_and_refuse(a, t, &token)
            .await
            .map_err(|e| format!("dropping an index: {e}"))?;
        Ok(format!("{own}; {many}; {phone}; {cue}; {plan}; {gone}"))
    }
    .await;
    t.data(&token, "DELETE", "/collections/ix_posts", Value::Null).await;
    result
}

pub(crate) async fn indexes(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("indexes", true, d),
        Err(e) => {
            let said = a
                .eval::<String>("(document.querySelector('[role=dialog]') || document.body).innerText.replace(/\\s+/g, ' ').slice(0, 600)")
                .await
                .unwrap_or_default();
            r.record(
                "indexes",
                false,
                format!(
                    "{e} (at {}; the page says: {said}; the console: {:?})",
                    a.path().await,
                    a.console_errors()
                ),
            )
        }
    }
}
